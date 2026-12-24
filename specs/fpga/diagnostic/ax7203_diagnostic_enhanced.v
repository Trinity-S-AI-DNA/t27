module ax7203_diagnostic_enhanced #(
    parameter integer SYS_CLK_HZ = 200_000_000,
    parameter integer BAUD_RATE  = 115_200
)(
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
    // Clock domain crossing for reset
    // --------------------------------------------------------
    reg [1:0] rst_sync;
    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n)
            rst_sync <= 2'b00;
        else
            rst_sync <= {rst_sync[0], 1'b1};
    end
    wire rst = rst_sync[1];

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
    assign led_0 = rst_n;        // Reset monitor (1=OFF, 0=ON)
    assign led_1 = ~counter[25]; // Heartbeat @ ~2.98 Hz (active LOW = blink)
    assign led_2 = 1'b0;         // Constant ON (active LOW = 0 = ON)
    assign led_3 = 1'b1;         // Constant OFF (active LOW = 1 = OFF)

    // --------------------------------------------------------
    // UART Parameters
    // --------------------------------------------------------
    localparam integer BAUD_DIV = SYS_CLK_HZ / BAUD_RATE;
    localparam integer BAUD_CNT_W = $clog2(BAUD_DIV);

    // --------------------------------------------------------
    // UART TX: Counter pattern 0x00..0xFF
    // --------------------------------------------------------
    reg [BAUD_CNT_W-1:0] tx_baud_cnt;
    reg [3:0]            tx_bit_idx;
    reg [9:0]            tx_shift;  // start(0) + 8 data + stop(1)
    reg                  tx_active;
    reg [7:0]            tx_byte_counter;

    // --------------------------------------------------------
    // UART RX: sample incoming frame, publish byte + sequence number
    // --------------------------------------------------------
    reg [BAUD_CNT_W-1:0] rx_baud_cnt;
    reg [3:0]            rx_bit_idx;
    reg [9:0]            rx_shift;
    reg                  rx_active;
    reg [7:0]            rx_byte;      // Received 8-bit payload
    reg [15:0]           rx_seq;       // Increments once per received frame
    reg                  uart_rxd_d1, uart_rxd_d2;
    wire                 rx_start = (uart_rxd_d2 == 1'b1) && (uart_rxd_d1 == 1'b0);  // falling edge = start bit

    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n) begin
            uart_rxd_d1 <= 1'b1;
            uart_rxd_d2 <= 1'b1;
            rx_baud_cnt <= '0;
            rx_bit_idx  <= 4'd0;
            rx_shift    <= 10'b1111111111;
            rx_active   <= 1'b0;
            rx_byte     <= 8'd0;
            rx_seq      <= 16'd0;
        end else begin
            uart_rxd_d1 <= uart_rxd;
            uart_rxd_d2 <= uart_rxd_d1;

            if (!rx_active) begin
                if (rx_start) begin
                    rx_baud_cnt <= (BAUD_DIV >> 1);  // sample at middle of first bit
                    rx_bit_idx  <= 4'd0;
                    rx_active   <= 1'b1;
                end
            end else if (rx_baud_cnt == BAUD_DIV - 1) begin
                rx_baud_cnt <= '0;
                rx_shift    <= {uart_rxd_d1, rx_shift[9:1]};  // shift in new bit at MSB (LSB-first reception)
                if (rx_bit_idx == 4'd9) begin
                    // Frame received. Non-blocking semantics mean rx_shift still holds
                    // samples #1..#9 (start + data0..data7), so the payload is rx_shift[9:2].
                    rx_byte    <= rx_shift[9:2];  // extract 8-bit payload
                    rx_seq     <= rx_seq + 16'd1; // publish "new byte available"
                    rx_active  <= 1'b0;
                end else begin
                    rx_bit_idx <= rx_bit_idx + 1'b1;
                end
            end else begin
                rx_baud_cnt <= rx_baud_cnt + 1'b1;
            end
        end
    end

    // --------------------------------------------------------
    // TX scheduler: echo has priority over the free-running counter
    // --------------------------------------------------------
    reg [15:0] tx_seq_sent;   // Last RX sequence number already echoed
    wire       rx_has_new = (rx_seq != tx_seq_sent);

    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n) begin
            tx_baud_cnt     <= '0;
            tx_bit_idx      <= 4'd0;
            tx_shift        <= 10'b1111111111;
            tx_active       <= 1'b0;
            tx_byte_counter <= 8'd0;
            tx_seq_sent     <= 16'd0;
        end else begin
            if (!tx_active) begin
                if (rx_has_new) begin
                    // Echo received byte: LSB first, stop after frame
                    tx_shift        <= {1'b1, rx_byte, 1'b0};
                    tx_bit_idx      <= 4'd0;
                    tx_baud_cnt     <= '0;
                    tx_active       <= 1'b1;
                    tx_seq_sent     <= rx_seq;  // consume pending byte
                end else begin
                    // Load counter pattern 0x00, 0x01, 0x02...
                    tx_shift        <= {1'b1, tx_byte_counter, 1'b0};  // stop(1) + data + start(0) — LSB first
                    tx_bit_idx      <= 4'd0;
                    tx_baud_cnt     <= '0;
                    tx_active       <= 1'b1;
                    tx_byte_counter <= tx_byte_counter + 1'b1;
                end
            end else if (tx_baud_cnt == BAUD_DIV - 1) begin
                tx_baud_cnt <= '0;
                if (tx_bit_idx == 4'd9) begin
                    tx_active <= 1'b0;
                end else begin
                    tx_bit_idx <= tx_bit_idx + 1'b1;
                    tx_shift   <= tx_shift >> 1;  // SHIFT RIGHT: LSB first
                end
            end else begin
                tx_baud_cnt <= tx_baud_cnt + 1'b1;
            end
        end
    end

    assign uart_txd = tx_shift[0];  // LSB first

endmodule
