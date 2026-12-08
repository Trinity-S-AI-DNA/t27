// SPDX-License-Identifier: Apache-2.0
// tb_kv_control_door -- GENERIC ECSM deadline testbench.
//
// Spec-agnostic by construction: every per-machine value arrives from
// GENERATED artifacts (`t27c ecsm-gen-trace`), never hand-written here:
//   ecsm_consts.vh  -- STATE_W / N_TRANS / S_INITIAL localparams
//   ecsm_dut.vh     -- the generated DUT instantiation
//   bounds.mem      -- hex `within` bounds per transition
//   stimulus.mem    -- hex {target_state<<8 | guard_mask} per transition
//
// Per transition the tb applies the guard mask, waits an optional environment
// stall (+STALL=<ms>), then measures how long the DUT takes to land on the
// plan's target state -- in whole milliseconds. It writes one honest fact per
// transition:
//   {"event_index":N,"state":S,"measured_ms":M}
// On timeout it writes measured_ms = bound + 1 (the transition took MORE than
// the spec allows) and keeps counting deadline overruns.
//
// Timescale: 1 time unit = 1us; 1 ms = 1000 units. Run from the repo root:
//   vvp evidence/kv_control_ecsm/tb_door.vvp +FACTS=<path> [+STALL=<ms>]
`timescale 1us/1ns
`default_nettype none
module tb;
    `include "ecsm_consts.vh"
    `include "ecsm_dut.vh"

    localparam integer MS_IN_US = 1000;
    localparam integer MAX_TRANS = 64;

    reg clk = 1'b0;
    always #0.5 clk = ~clk;  // 1us period

    reg         rst_n = 1'b0;
    reg  [15:0] g = 16'h0;
    wire [STATE_W-1:0] state;

    reg [63:0] bounds [0:MAX_TRANS-1];
    reg [63:0] stim   [0:MAX_TRANS-1];

    reg [8*128-1:0] facts_file;
    integer stall_ms;
    integer fd;
    integer i;
    integer errors;
    reg [63:0] bound_ms;
    reg [STATE_W-1:0] target;
    reg [15:0] mask;
    integer measured_us;
    integer measured_ms;
    reg [63:0] t0;

    initial begin
        if (!$value$plusargs("FACTS=%s", facts_file))
            facts_file = "evidence/kv_control_ecsm/facts.jsonl";
        if (!$value$plusargs("STALL=%d", stall_ms))
            stall_ms = 0;

        $readmemh("evidence/kv_control_ecsm/bounds.mem", bounds, 0, N_TRANS-1);
        $readmemh("evidence/kv_control_ecsm/stimulus.mem", stim, 0, N_TRANS-1);

        fd = $fopen(facts_file, "w");
        if (fd == 0) begin
            $display("ECSM TB ERROR: cannot open facts file");
            $finish;
        end

        // reset the DUT into the spec's initial state
        rst_n = 1'b0;
        @(posedge clk);
        #0.1 rst_n = 1'b1;
        #0.1;

        errors = 0;
        for (i = 0; i < N_TRANS; i = i + 1) begin
            bound_ms = bounds[i];
            target   = stim[i][STATE_W+7:8];
            mask     = stim[i][7:0];

            t0 = $time;
            g  = mask;

            // optional environment stall (a real, measured wait)
            if (stall_ms > 0)
                repeat (stall_ms * MS_IN_US) @(posedge clk);
            measured_us = $time - t0;

            // wait for the DUT to land on the plan's target state
            while (state !== target && (measured_us <= (bound_ms * MS_IN_US))) begin
                @(posedge clk);
                #0.1;
                measured_us = $time - t0;
            end

            if (state !== target) begin
                measured_ms = bound_ms + 1;  // honest: MORE than the bound
                errors = errors + 1;
            end else begin
                measured_ms = measured_us / MS_IN_US;
            end

            $fwrite(fd, "{\"event_index\":%0d,\"state\":%0d,\"measured_ms\":%0d}\n",
                    i, state, measured_ms);

            g = 16'h0;
            #0.2;
        end

        $fclose(fd);
        $display("ECSM TB: %0d transitions measured, %0d deadline overruns, stall=%0d ms",
                 N_TRANS, errors, stall_ms);
        $finish;
    end
endmodule
