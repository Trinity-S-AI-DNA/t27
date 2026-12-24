// Minimal AX7203 test: LED blink + continuous UART 0x55 output
// Pin mapping:
//   N15 = UART_TX -> CP2102N RX
//   P20 = UART_RX <- CP2102N TX
//   R4/T4 = 200 MHz differential clock
//   B13/C13/D14/D15 = user LEDs (active LOW)

module uart_minimal_top (
    input  wire clk200_p,
    input  wire clk200_n,
    output wire uart_tx_pin,
    input  wire uart_rx_pin,
    output wire led_b13,
    output wire led_c13,
    output wire led_d14,
    output wire led_d15
);

    // Simple oscillator from inverter chain (approx 5-10 MHz)
    (* KEEP = "TRUE" *) wire osc;
    (* KEEP = "TRUE" *) wire chain [19:0];

    assign chain[0] = ~chain[19];
    genvar i;
    generate
        for (i = 1; i < 20; i = i + 1) begin : inv_chain
            (* KEEP = "TRUE" *) LUT1 #(.INIT(2'b01)) inv (
                .I0(chain[i-1]),
                .O(chain[i])
            );
        end
    endgenerate
    assign osc = chain[19];

    // 24-bit blink counter
    reg [23:0] blink_cnt = 0;
    always @(posedge osc) begin
        blink_cnt <= blink_cnt + 1;
    end

    // LEDs: active LOW
    assign led_b13 = ~blink_cnt[22];
    assign led_c13 = ~blink_cnt[21];
    assign led_d14 = ~blink_cnt[20];
    assign led_d15 = ~blink_cnt[19];

    // UART TX: send continuous 0x55 at ~100kbaud derived from osc
    reg [15:0] uart_div = 0;
    reg [3:0]  uart_bit = 0;
    reg        uart_tx_reg = 1'b1;
    reg        uart_busy = 1'b0;

    always @(posedge osc) begin
        if (!uart_busy) begin
            uart_div <= uart_div + 1;
            if (uart_div == 16'd100) begin  // ~100kbaud at ~10MHz osc
                uart_div <= 0;
                uart_busy <= 1'b1;
                uart_bit <= 0;
                uart_tx_reg <= 1'b0;  // start bit
            end
        end else begin
            uart_div <= uart_div + 1;
            if (uart_div == 16'd100) begin
                uart_div <= 0;
                uart_bit <= uart_bit + 1;
                if (uart_bit < 8) begin
                    uart_tx_reg <= (uart_bit % 2 == 0) ? 1'b0 : 1'b1;  // 0x55 = 01010101
                end else if (uart_bit == 8) begin
                    uart_tx_reg <= 1'b1;  // stop bit
                    uart_busy <= 1'b0;
                end
            end
        end
    end

    assign uart_tx_pin = uart_tx_reg;

endmodule
