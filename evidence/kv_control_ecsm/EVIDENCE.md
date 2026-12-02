# Evidence: first ECSM as a .t27 spec (kv_control MVP)

Date: 2026-12-02. Branch: `ecsm-kv-control-m1`, based on `origin/master`
(0ea1164b0). Binary: `t27c` 0.5.2 (installed `~/.local/bin/t27c`,
master-compatible).

Architecture (per corrected ONE SHOT): `.t27` is the single source of truth
for the ECSM; `t27b` is the gate-control layer that lowers the constructs onto
the gate/kv/attention primitives; `t27c` is the compiler (check, test-report,
gen-verilog). No new file extension, no new spec language.

## Artifacts + sha256

- `specs/kv_cache/kv_control.t27`
  b7ad9cd6ada585debb0235464ae2bb53fb1037e16cc2e265e92a63c9138b3a01
- `gen/verilog/kv_cache/kv_control.v` (t27c gen-verilog output)
  3de4c8f670a7b9394f2cae5c40e486392a4d67c20efb0000855c2820360912c6
- `evidence/kv_control_ecsm/test_report.txt`, `icarus.log`, `yosys.log`
  (verbatim outputs of steps 2, 4, 5 below)

The iverilog testbench is NOT committed as a `.v` file: the own-language rule
(owner 2026-10-05) denies new hand-written foreign files and
`tools/policy/foreign-exceptions.txt` has no entry for it. It is carried here
verbatim instead; to re-run step 4, save it as `tb_kv_control.v`.

## The spec's machine

States: Empty=0 Appended=1 QKDone=2 SoftmaxDone=3 TokenEmitted=4 Done=5.
Events: token_ready q_ready scores_ready weights_ready next_token.
Guards: context_valid bank_valid softmax_precision_ok accumulator_ok.
Actions (t27b gate-control primitives, contract declared in-spec):
kv_append kv_read kv_window kv_precision kv_bank attention_qk
attention_softmax attention_v_accum.
`on_comb` IS the transition function, exposed as the `result` output port
(T81). A false guard holds the state: fail-closed. Tests cover every forward
transition, every refusal, and a negative control (terminal Done with all
guards true).

## Pipeline (run from the branch root)

1. `t27c parse specs/kv_cache/kv_control.t27` — AST OK.
2. `t27c test-report specs/kv_cache/kv_control.t27` — exit 0:
   7 tests / 7 pass / 0 FAIL / 100.0%; invariant proved (comptime).
   `t27c fmt` output is byte-identical to the committed spec (claw-suggest clean).
3. `t27c gen-verilog specs/kv_cache/kv_control.t27` — exit 0. Real data
   ports: state, context_valid, bank_valid, softmax_ok, accum_ok in; result out.
4. Icarus bit-exact — exit 0 (testbench below):
   `iverilog -o tb.vvp tb_kv_control.v gen/verilog/kv_cache/kv_control.v && vvp tb.vvp`
   `BITEXACT OK: all 11 vectors pass` (5 forward transitions, 5 fail-closed
   holds, 1 terminal Done).
5. Yosys — exit 0:
   `yosys -p "read_verilog gen/verilog/kv_cache/kv_control.v; synth -top unknown; stat"`
   60 cells: 21 $_AND_, 20 $_NOR_, 9 $_NAND_, 3 $_ANDNOT_, 3 $_OR_,
   2 $_ORNOT_, 2 $_MUX_.

## Testbench (quoted; not committed as a file, see note above)

```verilog
`timescale 1ns/1ps
// Bit-exact testbench for the ECSM kv_control transition surface.
// Vectors mirror specs/kv_cache/kv_control.t27 test blocks 1:1.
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
        begin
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
        check(0, 1, 0, 0, 0, 1);   // Empty -> Appended        (kv_append)
        check(1, 0, 1, 0, 0, 2);   // Appended -> QKDone       (attention_qk)
        check(2, 0, 0, 1, 0, 3);   // QKDone -> SoftmaxDone    (attention_softmax)
        check(3, 0, 0, 0, 1, 4);   // SoftmaxDone -> TokenEmitted (v_accum)
        check(4, 1, 0, 0, 0, 1);   // TokenEmitted -> Appended (next_token loop)
        check(0, 0, 0, 0, 0, 0);
        check(1, 0, 0, 0, 0, 1);
        check(2, 0, 0, 0, 0, 2);
        check(3, 0, 0, 0, 0, 3);
        check(4, 0, 0, 0, 0, 4);
        check(5, 1, 1, 1, 1, 5);   // Done is terminal even with every guard true

        if (errors == 0)
            $display("BITEXACT OK: all 11 vectors pass");
        else
            $display("BITEXACT FAIL: %0d vector errors", errors);
        $finish;
    end
endmodule
```

## Verbatim outputs (icarus/yosys; *.log is gitignored, so carried here)

Icarus (`iverilog -o tb.vvp tb_kv_control.v gen/verilog/kv_cache/kv_control.v && vvp tb.vvp`):
```
BITEXACT OK: all 11 vectors pass
```

Yosys (`yosys -p "read_verilog gen/verilog/kv_cache/kv_control.v; synth -top unknown; stat"`), stat section:
```
=== unknown ===

        +----------Local Count, excluding submodules.
        | 
       72 wires
      149 wire bits
       15 public wires
       92 public wire bits
       10 ports
       52 port bits
       60 cells
        3   $_ANDNOT_
       21   $_AND_
        2   $_MUX_
        9   $_NAND_
       20   $_NOR_
        2   $_ORNOT_
        3   $_OR_
```

## Proven / not proven

- PROVEN: the spec parses, typechecks and passes on master's shipping t27c
  (7/7, invariant comptime-proved, fmt-clean); gen-verilog emits a real
  transition surface; RTL is bit-exact against 11 vectors in iverilog and
  synthesizes clean in Yosys.
- NOT PROVEN: the `machine { ... }` ECSM block syntax — a contextual parser
  for it exists as uncommitted work on branch `ecsm-machine-m1`
  (bootstrap/src/compiler.rs) and does not parse a machine block yet; this
  MVP uses the module+on_comb form the shipping compiler already accepts.
- gen-verilog emits the module name `unknown` for this spec (backend naming
  quirk, cosmetic; the testbench instantiates `unknown` accordingly).

## Re-run note

The logs in this directory were produced in this worktree with the installed
master-compatible `t27c` 0.5.2; every command above is reproducible from the
branch root. Nothing here is sealed; a seal needs a master-built t27c and the
owner's seal procedure.
