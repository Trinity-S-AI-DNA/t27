// Wrapper unit top for LUT measurement of gf8_add.
// Instantiates gf8_add with plain IO ports (no clocks/resets).
`default_nettype none
module gf8_unit_top (
    input  wire [7:0] a,
    input  wire [7:0] b,
    output wire [7:0] result
);
    gf8_add u_add (
        .a(a),
        .b(b),
        .result(result)
    );
endmodule
