`timescale 1ns/1ps

module tb_ax7203_simple();

    // Clock: 200 MHz = 5 ns period
    reg clk200;
    reg rst_n;
    wire uart_txd;

    // Simple counter to generate clock
    initial begin
        clk200 = 0;
        forever #2.5 clk200 = ~clk200;  // 200 MHz
    end

    // Instantiate the design
    ax7203_diagnostic uut (
        .clk200_p(clk200),
        .clk200_n(clk200),  // simplified: use single-ended clock for simulation
        .rst_n(rst_n),
        .led_0(),
        .led_1(),
        .led_2(),
        .led_3(),
        .uart_txd(uart_txd)
    );

    // Reset sequence
    initial begin
        rst_n = 0;
        #100;
        rst_n = 1;
        #1000;
        $finish;
    end

    // Waveform dump
    initial begin
        $dumpfile("tb_ax7203_simple.vcd");
        $dumpvars(0, tb_ax7203_simple);
    end

endmodule
