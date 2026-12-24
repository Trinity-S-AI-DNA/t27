module ax7203_diagnostic (
    input  wire        clk200_p,    // 200MHz differential clock positive (R4)
    input  wire        clk200_n,    // 200MHz differential clock negative (T4)
    input  wire        rst_n,       // Active-low reset button (T6, pulled up on board)
    output wire        led_0,       // LED1 on B13 (active LOW)
    output wire        led_1,       // LED2 on C13 (active LOW)
    output wire        led_2,       // LED3 on D14 (active LOW)
    output wire        led_3,       // LED4 on D15 (active LOW)
    output wire        uart_txd,    // UART TX to CP2102 RX (N15)
    input  wire        uart_rxd     // UART RX from CP2102 TX (P20)
);

    // --------------------------------------------------------
    // Clock input buffer (200MHz differential)
    // --------------------------------------------------------
    wire clk200;
    IBUFDS #(
        .DIFF_TERM("FALSE"),
        .IOSTANDARD("DIFF_SSTL15")
    ) clk200_buf (
        .I  (clk200_p),
        .IB (clk200_n),
        .O  (clk200)
    );

    // --------------------------------------------------------
    // Simple 32-bit free-running counter @ 200MHz
    // --------------------------------------------------------
    reg [31:0] counter;
    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n)
            counter <= 32'd0;
        else
            counter <= counter + 1'b1;
    end

    // --------------------------------------------------------
    // DIAGNOSTIC LED MAPPING (active LOW outputs)
    // --------------------------------------------------------
    
    // LED0 (B13): Reset monitor (LED is ACTIVE LOW per AX7203 schematic)
    //   - Reset NOT pressed: rst_n = 1 (pulled up) -> led_0 = 1 -> LED OFF
    //   - Reset PRESSED:    rst_n = 0 -> led_0 = 0 -> LED ON
    //   - If LED stuck ON  -> reset pin stuck low / pull-up missing
    //   - If LED toggles   -> reset pin floating
    assign led_0 = rst_n;  // active LOW output: 1 = LED OFF, 0 = LED ON

    // LED1 (C13): Clock/heartbeat @ ~2.98 Hz (200MHz / 2^26)
    //   - Should BLINK at ~3Hz if 200MHz clock is running
    //   - If solid ON or solid OFF -> clock not running / DIFF_SSTL15 issue
    assign led_1 = ~counter[25];  // active LOW: toggle = blink (~2.98 Hz at 200MHz)

    // LED2 (D14): Constant ON test (LED is ACTIVE LOW)
    //   - Should be solid ON (output LOW) if LED pin/polarity correct
    //   - If solid OFF (output HIGH) -> LED pin wrong or polarity inverted in XDC
    assign led_2 = 1'b0;  // active LOW output: 0 = LED ON

    // LED3 (D15): Constant OFF test (LED is ACTIVE LOW)
    //   - Should be solid OFF (output HIGH) if LED pin/polarity correct
    //   - If solid ON (output LOW) -> LED pin wrong or polarity inverted in XDC
    assign led_3 = 1'b1;  // active LOW output: 1 = LED OFF

    // --------------------------------------------------------
    // UART: Simple 115200 baud transmitter sending 0x55 pattern
    // 200MHz / 115200 = 1736 cycles per bit
    // VERIFIED on silicon 2026-12-19 16:21: measured 115209.76 baud,
    // implied clock 200.0041 MHz, 285184 bytes all 0x55, 0 framing errors.
    // evidence/uart_ax7203_diagnostic_115200.log
    // (160000 baud / BAUD_DIV=1250 was a probe-side mismatch, NOT the design rate)
    // --------------------------------------------------------
    localparam integer BAUD_DIV = 1736;  // 200_000_000 / 115200 = 1736
    localparam integer BAUD_CNT_W = 11;  // ceil(log2(1736)) = 11

    reg [BAUD_CNT_W-1:0] baud_cnt;
    reg [3:0]            bit_idx;
    reg [9:0]            tx_shift;  // start(0) + 8 data + stop(1)
    reg                  tx_active;

    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n) begin
            baud_cnt  <= '0;
            bit_idx   <= 4'd0;
            tx_shift  <= 10'b1111111111;  // line held high when idle
            tx_active <= 1'b0;
        end else begin
            if (!tx_active) begin
                // Load new frame: 0x55 = 8'b01010101
                tx_shift  <= {1'b1, 8'h55, 1'b0};  // stop(1) + data(0x55) + start(0) — LSB first
                bit_idx   <= 4'd0;
                baud_cnt  <= '0;
                tx_active <= 1'b1;
            end else if (baud_cnt == BAUD_DIV - 1) begin
                baud_cnt <= '0;
                if (bit_idx == 4'd9) begin
                    tx_active <= 1'b0;
                end else begin
                    bit_idx <= bit_idx + 1'b1;
                    tx_shift <= tx_shift >> 1;  // <<< SHIFT RIGHT: LSB first
                end
            end else begin
                baud_cnt <= baud_cnt + 1'b1;
            end
        end
    end

    assign uart_txd = tx_shift[0];  // LSB first

endmodule