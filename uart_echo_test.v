// ============================================================================
// UART Echo Test for AX7203 (Artix-7 200T)
// Single always block: TX + RX + echo. No multi-driven nets.
// =============================================================================
//
// Clock: 200 MHz diff (R4/T4 SiT9102)
// UART: 160000 baud (N15 TX, P20 RX) -> CP2102GM -> Mac
// Boot: "Hello from AX7203!"
// Echo: every RX byte echoed back
//
// Phi^2 + 1/phi^2 = 3 | TRINITY
// =============================================================================

`timescale 1ns / 1ps
`default_nettype none

module uart_echo_test (
    input  wire clk200_p,   // 200 MHz diff +  (R4, bank 34)
    input  wire clk200_n,   // 200 MHz diff -  (T4, bank 34)
    input  wire rst_n,      // Active-low reset (T6)
    output wire uart_tx,    // TX (N15)  -> CP2102GM
    input  wire uart_rx,    // RX (P20)  <- CP2102GM
    output wire led_d5,     // LED1 (B13)
    output wire led_d6,     // LED2 (C13)
    output wire led_d7,     // LED3 (D14)
    output wire led_d8      // LED4 (D15)
);

    // ---- Clock ----
    wire clk200;
    IBUFDS #(.DIFF_TERM("FALSE"), .IOSTANDARD("DIFF_SSTL15"))
        clk_buf (.I(clk200_p), .IB(clk200_n), .O(clk200));

    // ---- Config ----
    localparam BAUD_DIV = 1736;  // 200 MHz / 115200

    // ---- Boot ROM ----
    reg [7:0] boot_rom [0:17];
    initial begin
        boot_rom[0]=8'h48; boot_rom[1]=8'h65; boot_rom[2]=8'h6C;
        boot_rom[3]=8'h6C; boot_rom[4]=8'h6F; boot_rom[5]=8'h20;
        boot_rom[6]=8'h66; boot_rom[7]=8'h72; boot_rom[8]=8'h6F;
        boot_rom[9]=8'h6D; boot_rom[10]=8'h20; boot_rom[11]=8'h41;
        boot_rom[12]=8'h58; boot_rom[13]=8'h37; boot_rom[14]=8'h32;
        boot_rom[15]=8'h30; boot_rom[16]=8'h33; boot_rom[17]=8'h21;
    end

    // =====================================================================
    // SINGLE ALWAYS BLOCK: TX FSM + RX FSM + echo
    //
    // TX frame: {stop(1), data[7:0], start(0)} = 10 bits in tx_shift[9:0]
    //   tx_shift[0] = start bit (0), tx_shift[1..8] = data LSB-first,
    //   tx_shift[9] = stop bit (1)
    //   Output tx_shift[0] each bit period, shift right, fill MSB=1.
    // =====================================================================

    // TX state
    reg        tx_busy     = 1'b0;
    reg [9:0]  tx_shift    = 10'h200;   // {1,00000000,0} = idle start
    reg [3:0]  tx_bit      = 4'd0;
    reg [11:0] tx_baud     = 12'd0;
    reg        tx_done     = 1'b0;
    reg [5:0]  msg_idx     = 6'd0;
    reg [27:0] boot_delay  = 28'd0;   // ~2 s delay before boot msg

    // RX state
    reg        rx_busy     = 1'b0;
    reg [7:0]  rx_shift    = 8'd0;
    reg [3:0]  rx_bit      = 4'd0;
    reg [11:0] rx_baud     = 12'd0;
    reg        rx_prev     = 1'b1;
    reg        rx_stop     = 1'b0;    // captured stop bit

    // Echo buffer
    reg [7:0]  echo_buf    = 8'd0;
    reg        echo_pending= 1'b0;

    // Falling-edge detect for start bit
    wire rx_start = rx_prev & ~uart_rx;

    // TX output: idle = high, transmitting = LSB of tx_shift
    assign uart_tx = tx_busy ? tx_shift[0] : 1'b1;

    // =====================================================================
    // Master clock
    // =====================================================================
    always @(posedge clk200) begin
        // Sample uart_rx every cycle
        rx_prev <= uart_rx;

        if (!rst_n) begin
            tx_busy <= 0; tx_shift <= 10'h200; tx_bit <= 0; tx_baud <= 0;
            tx_done <= 0; msg_idx <= 0; boot_delay <= 0;
            rx_busy <= 0; rx_shift <= 0; rx_bit <= 0; rx_baud <= 0;
            rx_stop <= 0; echo_buf <= 0; echo_pending <= 0;
        end
        else begin
            // ---- TX FSM ----
            if (tx_busy) begin
                // Transmitting: output tx_shift[0], shift right each bit
                if (tx_baud >= BAUD_DIV - 1) begin
                    tx_baud <= 0;
                    if (tx_bit >= 4'd10) begin
                        tx_busy <= 1'b0;  // frame done
                    end else begin
                        tx_shift <= {1'b1, tx_shift[9:1]};
                        tx_bit <= tx_bit + 1;
                    end
                end else begin
                    tx_baud <= tx_baud + 1;
                end
            end
            else if (!tx_done && boot_delay >= 28'd200000000) begin
                // Send next boot byte: {stop, data[7:0], start}
                tx_shift <= {1'b1, boot_rom[msg_idx], 1'b0};
                tx_bit   <= 4'd0;
                tx_baud  <= 12'd0;
                tx_busy  <= 1'b1;
                msg_idx  <= msg_idx + 1;
                if (msg_idx >= 6'd17) begin
                    tx_done <= 1'b1;
                end
            end
            else if (!tx_done && boot_delay < 28'd200000000) begin
                boot_delay <= boot_delay + 1;
            end
            else if (echo_pending) begin
                // Echo received byte: {stop, data[7:0], start}
                tx_shift <= {1'b1, echo_buf, 1'b0};
                tx_bit   <= 4'd0;
                tx_baud  <= 12'd0;
                tx_busy  <= 1'b1;
                echo_pending <= 1'b0;
            end

            // ---- RX FSM (start detect + mid-bit sampling) ----
            if (!rx_busy) begin
                if (rx_start) begin
                    rx_busy <= 1;
                    rx_bit  <= 0;
                    rx_baud <= BAUD_DIV / 2;  // sample at mid-bit
                end
            end
            else if (rx_busy) begin
                if (rx_baud >= BAUD_DIV - 1) begin
                    rx_baud <= 0;
                    if (rx_bit < 4'd8) begin
                        // Sample data bit, LSB-first: bit0 arrives first
                        // Shift right: new bit goes to [7], old bits shift to [6:0]
                        rx_shift <= {uart_rx, rx_shift[7:1]};  // UART RX is already inverted by CP2102GM
                        rx_bit <= rx_bit + 1;
                    end
                    else if (rx_bit < 4'd9) begin
                        // Stop bit: check it's high
                        rx_stop <= uart_rx;
                        rx_bit <= rx_bit + 1;
                    end
                    else begin
                        // Frame complete: store echo, clear busy
                        rx_busy <= 0;
                        rx_bit  <= 0;
                        echo_buf <= rx_shift;
                        echo_pending <= 1'b1;
                    end
                end
                else begin
                    rx_baud <= rx_baud + 1;
                end
            end
            else begin
                // RX idle: detect start bit (falling edge)
                if (rx_start) begin
                    rx_busy <= 1;
                    rx_bit  <= 0;
                    rx_baud <= BAUD_DIV / 2;  // mid-bit sampling
                end
            end
        end
    end

    // =====================================================================
    // LED blink — confirms clock running
    // =====================================================================
    reg [28:0] led_cnt = 0;
    assign led_d5 = ~led_cnt[28];
    assign led_d6 =  led_cnt[27];
    assign led_d7 =  led_cnt[26];
    assign led_d8 =  uart_tx;  // DIAG: show uart_tx on LED8

    always @(posedge clk200) begin
        if (!rst_n) led_cnt <= 0;
        else        led_cnt <= led_cnt + 1;
    end

endmodule
