// Simple blinky on ALINX AX7203 using R4/T4 200 MHz differential clock
// LEDs: B13, C13, D14, D15 (active LOW per ALINX manual)

module m5_r4t4_blinky (
    input  wire clk200_p,    // R4, DIFF_SSTL15 (200 MHz +)
    input  wire clk200_n,    // T4, DIFF_SSTL15 (200 MHz -)
    output wire led_d5,      // LED1 B13 active LOW
    output wire led_d6,      // LED2 C13 active LOW
    output wire led_d7,      // LED3 D14 active LOW
    output wire led_d8       // LED4 D15 active LOW
);

    // IBUFDS for differential clock
    wire clk200;
    IBUFDS #(
        .DIFF_TERM("FALSE"),
        .IOSTANDARD("DIFF_SSTL15")
    ) clk_buf (
        .I(clk200_p),
        .IB(clk200_n),
        .O(clk200)
    );

    // 24-bit counter @ 200 MHz -> MSB toggles at ~200MHz / 2^24 ≈ 11.9 Hz
    reg [23:0] ctr = 24'd0;
    always @(posedge clk200) begin
        ctr <= ctr + 1;
    end

    // Each LED at different frequency for visual confirmation
    assign led_d5 = ~ctr[23];  // ~12 Hz on B13
    assign led_d6 = ~ctr[22];  // ~24 Hz on C13
    assign led_d7 = ~ctr[21];  // ~48 Hz on D14
    assign led_d8 = ~ctr[20];  // ~96 Hz on D15

endmodule