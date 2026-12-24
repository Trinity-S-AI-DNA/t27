// Minimal AX7203 LED blink test using 200MHz clock (single-ended)
// Pin mapping:
//   R4 = 200 MHz clock input (single-ended)
//   B13/C13/D14/D15 = user LEDs (active LOW)

module led_blink_top (
    input  wire clk200_p,
    output wire led_b13,
    output wire led_c13,
    output wire led_d14,
    output wire led_d15
);

    // Simple input buffer for clock
    wire clk200;
    IBUF clk_buf (
        .I(clk200_p),
        .O(clk200)
    );

    // 32-bit blink counter
    reg [31:0] blink_cnt = 0;
    always @(posedge clk200) begin
        blink_cnt <= blink_cnt + 1;
    end

    // LEDs: active LOW, blink at different rates (~200 MHz / 2^N)
    assign led_b13 = ~blink_cnt[26];  // ~1.49 Hz
    assign led_c13 = ~blink_cnt[25];  // ~2.98 Hz
    assign led_d14 = ~blink_cnt[24];  // ~5.96 Hz
    assign led_d15 = ~blink_cnt[23];  // ~11.92 Hz

endmodule
