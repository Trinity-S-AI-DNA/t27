`timescale 1ns/1ps

// Mock of the Xilinx IBUFDS primitive for Icarus simulation.
// Passes the positive differential input through to the buffer output.
module IBUFDS #(
    parameter DIFF_TERM = "FALSE",
    parameter IOSTANDARD = "DEFAULT"
) (
    input  I,
    input  IB,
    output O
);
    assign O = I;
endmodule

// Testbench for the REAL ax7203_diagnostic module.
// Instantiates the source file under test -- no copy of the logic here.
module tb_ax7203_uart;

    reg  clk200_p;
    reg  clk200_n;
    reg  rst_n;
    reg  uart_rxd;
    wire led_0, led_1, led_2, led_3, uart_txd;

    // 200 MHz differential pair: 5 ns period, 180 degree phase offset
    initial begin
        clk200_p = 1'b0;
        clk200_n = 1'b0;
        forever #2.5 begin
            clk200_p = ~clk200_p;
            clk200_n = ~clk200_n;
        end
    end

    ax7203_diagnostic uut (
        .clk200_p (clk200_p),
        .clk200_n (clk200_n),
        .rst_n    (rst_n),
        .led_0    (led_0),
        .led_1    (led_1),
        .led_2    (led_2),
        .led_3    (led_3),
        .uart_txd (uart_txd),
        .uart_rxd (uart_rxd)
    );

    initial begin
        rst_n   = 1'b0;
        uart_rxd = 1'b1;
        #100;
        rst_n = 1'b1;
        // 8 UART frames at 160000 baud: each frame is 10 bits * 6250 ns = 62500 ns
        #520000;
        $finish;
    end

    initial begin
        $dumpfile("tb_ax7203_uart.vcd");
        $dumpvars(0, tb_ax7203_uart);
    end

endmodule
