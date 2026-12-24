module m5_clock_test (
    input  wire clk,       // 50 MHz single-ended clock from carrier board (E3)
    input  wire rst_n,     // Active-low reset from carrier board button (T6)
    output wire led_d5,    // LED1 (B13, active low)
    output wire led_d6,    // LED2 (C13, active low)
    output wire led_d7     // LED3 (D14, active low)
);

    reg [26:0] ctr = 27'd0;
    always @(posedge clk) begin
        if (!rst_n)
            ctr <= 27'd0;
        else
            ctr <= ctr + 1;
    end

    assign led_d5 = ~ctr[26];  // ~0.75 Hz blink on B13
    assign led_d6 = ctr[25];   // ~1.5 Hz blink on C13
    assign led_d7 = ctr[24];   // ~3 Hz blink on D14

endmodule