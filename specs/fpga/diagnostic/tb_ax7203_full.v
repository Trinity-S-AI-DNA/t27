`timescale 1ns/1ps

// Mock IBUFDS for simulation
module IBUFDS (
    input I,
    input IB,
    output O
);
    assign O = I;  // simplified: just pass through positive input
endmodule

// Clock/heartbeat logic
module ax7203_diagnostic_sim (
    input  wire        clk200,
    input  wire        rst_n,
    output wire        uart_txd
);

    reg [31:0] counter;
    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n)
            counter <= 32'd0;
        else
            counter <= counter + 1'b1;
    end

    localparam integer BAUD_DIV = 1250;
    localparam integer BAUD_CNT_W = 11;

    reg [BAUD_CNT_W-1:0] baud_cnt;
    reg [3:0]            bit_idx;
    reg [9:0]            tx_shift;
    reg                  tx_active;

    always @(posedge clk200 or negedge rst_n) begin
        if (!rst_n) begin
            baud_cnt  <= '0;
            bit_idx   <= 4'd0;
            tx_shift  <= 10'b1111111111;
            tx_active <= 1'b0;
        end else begin
            if (!tx_active) begin
                tx_shift  <= {1'b1, 8'h55, 1'b0};
                bit_idx   <= 4'd0;
                baud_cnt  <= '0;
                tx_active <= 1'b1;
            end else if (baud_cnt == BAUD_DIV - 1) begin
                baud_cnt <= '0;
                if (bit_idx == 4'd9) begin
                    tx_active <= 1'b0;
                end else begin
                    bit_idx <= bit_idx + 1'b1;
                end
            end else begin
                baud_cnt <= baud_cnt + 1'b1;
            end
        end
    end

    assign uart_txd = tx_shift[0];

endmodule

// Testbench
module tb_ax7203_full();

    reg clk200;
    reg rst_n;
    wire uart_txd;

    initial begin
        clk200 = 0;
        forever #2.5 clk200 = ~clk200;
    end

    ax7203_diagnostic_sim uut (
        .clk200(clk200),
        .rst_n(rst_n),
        .uart_txd(uart_txd)
    );

    initial begin
        rst_n = 0;
        #100;
        rst_n = 1;
        // Run long enough for multiple UART frames (each frame = 1250 * 10 = 12500 cycles = 62.5 us)
        // Let's run for 5 frames = ~312 us = ~312000 ns
        #350000;
        $finish;
    end

    initial begin
        $dumpfile("tb_ax7203_full.vcd");
        $dumpvars(0, tb_ax7203_full);
    end

endmodule
