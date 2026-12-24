module IBUFDS (output O, input I, input IB);
  assign O = I;
endmodule

module IBUFDS_GTE2 (output O, output ODIV2, input I, input IB, input CEB);
  assign O = I;
  assign ODIV2 = I;
endmodule

module BUFG (output O, input I);
  assign O = I;
endmodule

module FDPE (output Q, input D, input C, input CE, input PRE);
  reg Q;
  always @(posedge C or posedge PRE) begin
    if (PRE) Q <= 1'b1;
    else if (CE) Q <= D;
  end
endmodule

module FDCE (output Q, input D, input C, input CE, input CLR);
  reg Q;
  always @(posedge C or posedge CLR) begin
    if (CLR) Q <= 1'b0;
    else if (CE) Q <= D;
  end
endmodule

module IOBUF (inout IO, input I, input O, input T);
  assign IO = T ? 1'bz : O;
endmodule

module PLLE2_ADV #(
  parameter CLKIN1_PERIOD = 5.0,
  parameter REF_JITTER1 = 0.01,
  parameter COMPENSATION = "ZHOLD",
  parameter CLKFBOUT_MULT = 5,
  parameter CLKFBOUT_PHASE = 0.0,
  parameter DIVCLK_DIVIDE = 1,
  parameter CLKOUT0_DIVIDE = 1,
  parameter CLKOUT0_PHASE = 0.0,
  parameter CLKOUT0_DUTY_CYCLE = 0.5,
  parameter CLKOUT1_DIVIDE = 1,
  parameter CLKOUT1_PHASE = 0.0,
  parameter CLKOUT1_DUTY_CYCLE = 0.5,
  parameter CLKOUT2_DIVIDE = 1,
  parameter CLKOUT2_PHASE = 0.0,
  parameter CLKOUT2_DUTY_CYCLE = 0.5,
  parameter CLKOUT3_DIVIDE = 1,
  parameter CLKOUT3_PHASE = 0.0,
  parameter CLKOUT3_DUTY_CYCLE = 0.5,
  parameter CLKOUT4_DIVIDE = 1,
  parameter CLKOUT4_PHASE = 0.0,
  parameter CLKOUT4_DUTY_CYCLE = 0.5,
  parameter CLKOUT5_DIVIDE = 1,
  parameter CLKOUT5_PHASE = 0.0,
  parameter CLKOUT5_DUTY_CYCLE = 0.5
) (
  output CLKFBOUT,
  output LOCKED,
  output CLKOUT0,
  output CLKOUT1,
  output CLKOUT2,
  output CLKOUT3,
  output CLKOUT4,
  output CLKOUT5,
  input CLKIN1,
  input CLKFBIN,
  input RST,
  input PWRDWN,
  input CLKIN2,
  input CLKINSEL
);
  assign CLKFBOUT = 1'b0;
  assign LOCKED = 1'b1;
  assign CLKOUT0 = CLKIN1;
  assign CLKOUT1 = 1'b0;
  assign CLKOUT2 = 1'b0;
  assign CLKOUT3 = 1'b0;
  assign CLKOUT4 = 1'b0;
  assign CLKOUT5 = 1'b0;
endmodule

module IDELAYE2 #(
  parameter CINVCTRL_SEL = "FALSE",
  parameter DELAY_SRC = "IDATAIN",
  parameter HIGH_PERFORMANCE_MODE = "TRUE",
  parameter IDELAY_TYPE = "VAR_LOAD",
  parameter IDELAY_VALUE = 0,
  parameter REFCLK_FREQUENCY = 200.0,
  parameter SIGNAL_PATTERN = "DATA"
) (
  output CNTVALUEOUT,
  output DATAOUT,
  input C,
  input CE,
  input CINVCTRL,
  input CNTVALUEIN,
  input DATAIN,
  input IDATAIN,
  input INC,
  input LD,
  input LDPIPEEN,
  input REGRST
);
  assign CNTVALUEOUT = 5'b0;
  assign DATAOUT = IDATAIN;
endmodule
