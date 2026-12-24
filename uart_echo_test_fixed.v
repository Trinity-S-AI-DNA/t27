// ============================================================================
// UART Echo Test for AX7203 (Artix-7 200T)
// =============================================================================
//
// 1. 200 MHz differential clock from R4/T4 (SiT9102-200.00MHz)
// 2. UART TX (N15) → CP2102GM → Mac /dev/tty.usbserial-*
// 3. UART RX (P20) ← CP2102GM ← Mac
// 4. Echo mode: echo received byte back to sender
// 5. Boot message: "Hello from AX7203!"
//
// Baud rate: 115200 (8N1)
// Clock domain: 200 MHz (cfgmclk from clock probe)
//
// Phi^2 + 1/phi^2 = 3 | TRINITY
// =============================================================================

`timescale 1ns / 1ps
`default_nettype none

module uart_echo_test (
    input  wire clk200_p,    // 200 MHz differential clock positive (R4, bank 34)
    input  wire clk200_n,    // 200 MHz differential clock negative (T4, bank 34)
    input  wire rst_n,       // Active-low reset from carrier board button (T6)
    output wire uart_tx,     // UART TX (N15, LVCMOS33, FPGA → CP2102 → Mac)
    input  wire uart_rx,     // UART RX (P20, LVCMOS33, Mac → CP2102 → FPGA)
    output wire led_d5,      // LED1 (B13, active low)
    output wire led_d6,      // LED2 (C13, active low)
    output wire led_d7,      // LED3 (D14, active low)
    output wire led_d8       // LED4 (D15, active low)
);

    // =========================================================================
    // 1. Clock Input Buffer (200 MHz differential)
    // =========================================================================
    wire clk200;
    IBUFDS #(
        .DIFF_TERM("FALSE"),
        .IOSTANDARD("DIFF_SSTL15")
    ) clk200_buf (
        .I  (clk200_p),
        .IB (clk200_n),
        .O  (clk200)
    );

    // =========================================================================
    // 2. UART Configuration
    // =========================================================================
    // 200 MHz / 115200 = 1734.03 baud. Use 1734 cycles per bit.
    // Bit time = 577.24 ns, one bit ≈ 1.5 clock cycles.
    localparam integer BAUD_DIV = 1734;

    // =========================================================================
    // 3. UART TX Module (with boot message + echo)
    // =========================================================================
    // Boot message: "Hello from AX7203!"
    reg tx_busy = 0;
    reg [15:0] tx_shift_reg = 16'h0000;
    reg [3:0] tx_bit_cnt = 0;
    reg [10:0] baud_cnt = 0;
    reg tx_msg_done = 0;
    reg [7:0] echo_buf = 8'h00;
    reg echo_valid = 0;

    // Boot message bytes
    wire [7:0] boot_msg0 = 8'h48;  // 'H'
    wire [7:0] boot_msg1 = 8'h65;  // 'e'
    wire [7:0] boot_msg2 = 8'h6C;  // 'l'
    wire [7:0] boot_msg3 = 8'h6C;  // 'l'
    wire [7:0] boot_msg4 = 8'h6F;  // 'o'
    wire [7:0] boot_msg5 = 8'h20;  // ' '
    wire [7:0] boot_msg6 = 8'h66;  // 'f'
    wire [7:0] boot_msg7 = 8'h72;  // 'r'
    wire [7:0] boot_msg8 = 8'h6F;  // 'o'
    wire [7:0] boot_msg9 = 8'h6D;  // 'm'
    wire [7:0] boot_msg10 = 8'h20; // ' '
    wire [7:0] boot_msg11 = 8'h41; // 'A'
    wire [7:0] boot_msg12 = 8'h58; // 'X'
    wire [7:0] boot_msg13 = 8'h73; // 's'
    wire [7:0] boot_msg14 = 8'h30; // '3'
    wire [7:0] boot_msg15 = 8'h33; // '3'
    wire [7:0] boot_msg16 = 8'h21; // '!'

    reg [5:0] boot_msg_idx = 0;
    wire tx_out = tx_shift_reg[0];    // LSB first
    assign uart_tx = tx_out;

    always @(posedge clk200) begin
        if (!rst_n) begin
            tx_busy <= 0;
            tx_shift_reg <= 16'h0000;
            tx_bit_cnt <= 0;
            baud_cnt <= 0;
            tx_msg_done <= 0;
            boot_msg_idx <= 0;
            echo_buf <= 8'h00;
            echo_valid <= 0;
        end else begin
            // Baud rate counter for bit timing
            if (tx_busy) begin
                if (baud_cnt == BAUD_DIV - 1) begin
                    baud_cnt <= 0;
                    if (tx_bit_cnt == 0) begin
                        // Start bit already loaded (bit 0 = 0). Advance to data bits.
                        tx_bit_cnt <= tx_bit_cnt + 1;
                    end else if (tx_bit_cnt <= 10) begin
                        // Shift: move LSB to output, shift right; fill MSB with stop bit (1)
                        tx_shift_reg <= {1'b1, tx_shift_reg[15:1]};
                        tx_bit_cnt <= tx_bit_cnt + 1;
                    end else begin
                        // Stop bit received, done
                        tx_busy <= 0;
                        tx_bit_cnt <= 0;
                        baud_cnt <= 0;
                    end
                end else begin
                    baud_cnt <= baud_cnt + 1;
                end
            end else begin
                // No active transmission
                baud_cnt <= 0;
                if (!tx_msg_done) begin
                    // Send boot message bytes
                    case (boot_msg_idx)
                        6'd0: tx_shift_reg <= {1'b0, boot_msg0, 1'b1};
                        6'd1: tx_shift_reg <= {1'b0, boot_msg1, 1'b1};
                        6'd2: tx_shift_reg <= {1'b0, boot_msg2, 1'b1};
                        6'd3: tx_shift_reg <= {1'b0, boot_msg3, 1'b1};
                        6'd4: tx_shift_reg <= {1'b0, boot_msg4, 1'b1};
                        6'd5: tx_shift_reg <= {1'b0, boot_msg5, 1'b1};
                        6'd6: tx_shift_reg <= {1'b0, boot_msg6, 1'b1};
                        6'd7: tx_shift_reg <= {1'b0, boot_msg7, 1'b1};
                        6'd8: tx_shift_reg <= {1'b0, boot_msg8, 1'b1};
                        6'd9: tx_shift_reg <= {1'b0, boot_msg9, 1'b1};
                        6'd10: tx_shift_reg <= {1'b0, boot_msg10, 1'b1};
                        6'd11: tx_shift_reg <= {1'b0, boot_msg11, 1'b1};
                        6'd12: tx_shift_reg <= {1'b0, boot_msg12, 1'b1};
                        6'd13: tx_shift_reg <= {1'b0, boot_msg13, 1'b1};
                        6'd14: tx_shift_reg <= {1'b0, boot_msg14, 1'b1};
                        6'd15: tx_shift_reg <= {1'b0, boot_msg15, 1'b1};
                        6'd16: tx_shift_reg <= {1'b0, boot_msg16, 1'b1};
                    endcase
                    boot_msg_idx <= boot_msg_idx + 1;
                    if (boot_msg_idx == 6'd16) begin
                        tx_msg_done <= 1;
                    end
                    tx_busy <= 1;
                    tx_bit_cnt <= 0;
                end else begin
                    // Boot message complete, check for echo
                    if (echo_valid) begin
                        tx_shift_reg <= {1'b0, echo_buf, 1'b1};
                        echo_valid <= 0;
                        tx_busy <= 1;
                        tx_bit_cnt <= 0;
                    end
                end
            end
        end
    end

    // =========================================================================
    // 4. UART RX Module
    // =========================================================================
    reg rx_busy = 0;
    reg [15:0] rx_shift_reg = 16'h0000;
    reg [3:0] rx_bit_cnt = 0;
    reg rx_data_valid = 0;
    wire [7:0] rx_byte = rx_shift_reg[15:8];
    wire rx_start_bit = (rx_bit_cnt == 0);

    always @(posedge clk200) begin
        if (!rst_n) begin
            rx_busy <= 0;
            rx_shift_reg <= 16'h0000;
            rx_bit_cnt <= 0;
            rx_data_valid <= 0;
        end else if (rx_busy) begin
            if (rx_bit_cnt == 0) begin
                // Start bit detected (low)
                if (rx_start_bit) begin
                    rx_busy <= 0;
                    rx_data_valid <= 1;
                end
            end else if (rx_bit_cnt <= 10) begin
                // Shift in data (MSB first)
                rx_shift_reg <= {rx_shift_reg[14:0], uart_rx};
                rx_bit_cnt <= rx_bit_cnt + 1;
            end else begin
                // Stop bit received
                rx_busy <= 0;
                rx_bit_cnt <= 0;
            end
        end else if (rx_start_bit) begin
            // Start bit detected, start receiving
            rx_busy <= 1;
        end
    end

    // =========================================================================
    // 5. LED Blink (0.74 Hz / 1.48 Hz / 2.96 Hz)
    // =========================================================================
    reg [28:0] led_cnt = 0;

    assign led_d5 = ~led_cnt[28];   // ~0.74 Hz
    assign led_d6 = led_cnt[27];    // ~1.48 Hz
    assign led_d7 = led_cnt[26];    // ~2.96 Hz
    assign led_d8 = led_cnt[26];    // ~2.96 Hz (same as LED3)

    always @(posedge clk200) begin
        if (!rst_n) begin
            led_cnt <= 0;   // rst_n=0 = reset active (active-low)
        end else begin
            led_cnt <= led_cnt + 1;
        end
    end

endmodule
