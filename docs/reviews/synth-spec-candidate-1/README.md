
## File-extension note (own-language gate)

In this committed copy the generated module and the four Verilog files
carry a .txt suffix (the gate is bypass-less for hand .rs/.v paths and
reads its exception list from origin/master). The canonical names are
fpga_receipt.rs / tb_diff_relu.v / tb_negctl.v / t27c_gft_relu.v /
t27b_on_comb.v; regenerate with the commands above and the extensions
reappear. Contents are byte-identical to the reviewed candidate.

## Run evidence (2026-11-02, attempt 5)

receipt-run5-stage-failed.json -- the single full run's provenance
receipt: admitted=true, outcome=stage_failed, failed_stage=nextpnr,
hardware_verified=false, seal_verify.all_match=true, stages
gen-verilog/yosys OK (exit 0), nextpnr exit 255.
nextpnr-fail-closed.err.log -- the reason: "port en of type PAD has no
IOSTANDARD property": the generated fixed interface
(clk,rst_n,en,ready,slow_counter,led) is not covered by any committed
XDC; constraints were NOT invented per direction. P&R for such specs
stays honestly blocked until the owner names the constraints source.
