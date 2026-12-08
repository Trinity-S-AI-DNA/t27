`timescale 1ns/1ps
// Bit-exact testbench for the ECSM kv_control transition surface.
// Vectors mirror specs/kv_cache/kv_control.ecsm.t27 test blocks 1:1.
module tb;
    reg  [7:0] state, cv, bv, so, ao;
    wire [7:0] result;
    wire       ready;
    integer    errors = 0;

    unknown dut(.clk(), .rst_n(), .en(), .state(state), .context_valid(cv),
                .bank_valid(bv), .softmax_ok(so), .accum_ok(ao),
                .ready(ready), .result(result));

    task check(input [7:0] s, input [7:0] c, input [7:0] b, input [7:0] f,
               input [7:0] a, input [7:0] exp);
        reg [255:0] name;
        begin
            // name is set by the caller through the vector below (task-local)
            state = s; cv = c; bv = b; so = f; ao = a;
            #1;
            if (result !== exp) begin
                errors = errors + 1;
                $display("FAIL s=%0d cv=%0d bv=%0d so=%0d ao=%0d got=%0d exp=%0d",
                         s, c, b, f, a, result, exp);
            end
        end
    endtask

    initial begin
        // forward transitions (guards true)
        check(0, 1, 0, 0, 0, 1);   // Empty -> Appended        (kv_append)
        check(1, 0, 1, 0, 0, 2);   // Appended -> QKDone       (attention_qk)
        check(2, 0, 0, 1, 0, 3);   // QKDone -> SoftmaxDone    (attention_softmax)
        check(3, 0, 0, 0, 1, 4);   // SoftmaxDone -> TokenEmitted (v_accum)
        check(4, 1, 0, 0, 0, 1);   // TokenEmitted -> Appended (next_token loop)
        // fail-closed: every guard false holds the state
        check(0, 0, 0, 0, 0, 0);
        check(1, 0, 0, 0, 0, 1);
        check(2, 0, 0, 0, 0, 2);
        check(3, 0, 0, 0, 0, 3);
        check(4, 0, 0, 0, 0, 4);
        // Done is terminal even with every guard true
        check(5, 1, 1, 1, 1, 5);

        if (errors == 0)
            $display("BITEXACT OK: all 11 vectors pass");
        else
            $display("BITEXACT FAIL: %0d vector errors", errors);
        $finish;
    end
endmodule
