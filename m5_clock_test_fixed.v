module m5_clock_test (
    input  wire clk200_diff_p,    // 200MHz differential clock positive (R4, bank 34)
    input  wire clk200_diff_n,    // 200MHz differential clock negative (T4, bank 34)
    input  wire rst_n,       // Active-low reset from carrier board button (T6, pulled up on board)
    output wire led_d5,      // LED1 (B13, active low)
    output wire led_d6,      // LED2 (C13, active low)
    output wire led_d7,      // LED3 (D14, active low)
    output wire led_d8       // LED4 (D15, active low)
);

    // Clock input buffer (200MHz differential)
    wire clk200;
    IBUFDS #(
        .DIFF_TERM("FALSE"),
        .IOSTANDARD("LVDS_25")
    ) clk200_buf (
        .I  (clk200_diff_p),
        .IB (clk200_diff_n),
        .O  (clk200)
    );

    reg [28:0] ctr = 29'd0;
    always @(posedge clk200) begin
        if (!rst_n)
            ctr <= 29'd0;
        else
            ctr <= ctr + 1;
    end

    // At 200MHz: ctr[26] = ~2.96 Hz, ctr[27] = ~1.48 Hz, ctr[28] = ~0.74 Hz
    // Use the lowest bit for ~0.5 s blink steps so they are visible to the eye.
    assign led_d5 = ~ctr[28];  // ~0.74 Hz blink on B13
    assign led_d6 = ctr[27];   // ~1.48 Hz blink on C13
    assign led_d7 = ctr[26];   // ~2.96 Hz blink on D14
    assign led_d8 = ctr[26];   // ~2.96 Hz blink on D15 (same domain as LED3 for now)

endmodule