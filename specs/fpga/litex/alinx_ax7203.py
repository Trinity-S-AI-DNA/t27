#!/usr/bin/env python3
# SPDX-License-Identifier: BSD-2-Clause
# Copyright (c) 2024-2025, LiteX contributors. Created for ALINX AX7203 by t27.

"""
ALINX AX7203 Artix-7 FPGA Development Board LiteX Platform.

Board:  ALINX AX7203 (core board + carrier)
FPGA:   Xilinx Artix-7 XC7A200T-2FBG484C (xc7a200tfbg484-2)
DDR3:   2x Micron MT41J256M16HA-125 in parallel = x32, 1 GB total (BANK 34/35)
Clocks: 200 MHz differential on R4/T4 (clk200_p/clk200_n)
Reset:  T6 (active LOW, PULLUP)
UART:   CP2102GM on N15 (TX) / P20 (RX) @ 160000 baud (or 115200)
LEDs:   B13, C13, D14, D15 (active LOW)
Buttons: J21, E13 (user_btn 0/1)

DDR3 pinout per AX7203 User Manual §2.5:
- Bank 34: Address/Control (A[0:14], BA[0:2], RAS/CAS/WE/S0/ODT/RESET/CKE, CLK_P/CLK_N)
- Bank 35: DQ/DQS/DM (DQ[0:31], DQS_P[0:3], DQS_N[0:3], DM[0:3])
- VREF on DDR3_A[14] = V3 (IO_L6N_T0_VREF_34)
- IOSTANDARD: SSTL15 single-ended, DIFF_SSTL15 for CLK/DQS
- Termination: SLEW=FAST, IN_TERM=UNTUNED_SPLIT_40 on DQ/DQS
"""

from litex.build.generic_platform import Pins, Subsignal, IOStandard, Misc
from litex.build.xilinx import Xilinx7SeriesPlatform


# IOs ----------------------------------------------------------------------------------------------

_io = [
    # 200 MHz differential clock (sys_clk)
    ("clk200", 0,
        Subsignal("p", Pins("R4"), IOStandard("LVDS_25")),
        Subsignal("n", Pins("T4"), IOStandard("LVDS_25")),
    ),

    # Active-LOW reset button (T6)
    ("cpu_reset", 0, Pins("T6"), IOStandard("LVCMOS33"), Misc("PULLUP")),

    # User LEDs (active LOW)
    ("user_led", 0, Pins("B13"), IOStandard("LVCMOS33")),
    ("user_led", 1, Pins("C13"), IOStandard("LVCMOS33")),
    ("user_led", 2, Pins("D14"), IOStandard("LVCMOS33")),
    ("user_led", 3, Pins("D15"), IOStandard("LVCMOS33")),

    # User Buttons
    ("user_btn", 0, Pins("J21"), IOStandard("LVCMOS33")),
    ("user_btn", 1, Pins("E13"), IOStandard("LVCMOS33")),

    # UART (CP2102GM) - TX = FPGA out (N15), RX = FPGA in (P20)
    ("serial", 0,
        Subsignal("tx", Pins("N15"), IOStandard("LVCMOS33")),
        Subsignal("rx", Pins("P20"), IOStandard("LVCMOS33")),
    ),

    # DDR3 SDRAM (x32, 1 GB) - Bank 34 (addr/ctrl) + Bank 35 (data)
    ("ddram", 0,
        # Address / Control (Bank 34)
        Subsignal("a", Pins(
            "AA4 AB2 AA5 AB5 AB1 U3 W1 T1 V2 U2 Y1 W2 Y2 U1 V3",
            # A[0]  A[1]  A[2]  A[3]  A[4] A[5] A[6] A[7] A[8] A[9] A[10] A[11] A[12] A[13] A[14](VREF)
        ), IOStandard("SSTL15")),
        Subsignal("ba", Pins("AA3 Y3 Y4"), IOStandard("SSTL15")),  # BA[0] BA[1] BA[2]
        Subsignal("ras_n", Pins("V4"), IOStandard("SSTL15")),
        Subsignal("cas_n", Pins("W4"), IOStandard("SSTL15")),
        Subsignal("we_n", Pins("AA1"), IOStandard("SSTL15")),
        Subsignal("cs_n", Pins("AB3"), IOStandard("SSTL15")),  # S0 (chip select)
        Subsignal("odt", Pins("U5"), IOStandard("SSTL15")),
        Subsignal("reset_n", Pins("W6"), IOStandard("SSTL15")),
        Subsignal("cke", Pins("T5"), IOStandard("SSTL15")),
        # Differential clock (Bank 34)
        Subsignal("clk_p", Pins("R3"), IOStandard("DIFF_SSTL15")),
        Subsignal("clk_n", Pins("R2"), IOStandard("DIFF_SSTL15")),
        # Data / Strobes / Mask (Bank 35)
        Subsignal("dm", Pins("D2 G2 M2 M5"), IOStandard("SSTL15")),  # DM[0] DM[1] DM[2] DM[3]
        Subsignal("dq", Pins(
            "C2 G1 A1 F3 B2 F1 B1 E2 H3 G3 H2 H5 J1 J5 K1 H4 "
            "L4 M3 L3 J6 K3 K6 J4 L5 P1 N4 R1 N2 M6 N5 P6 P2"
        ), IOStandard("SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        Subsignal("dqs_p", Pins("E1 K2 M1 P5"), IOStandard("DIFF_SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),  # DQS[0:3]_P
        Subsignal("dqs_n", Pins("D1 J2 L1 P4"), IOStandard("DIFF_SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),  # DQS[0:3]_N
        # VREF on A[14] (V3) is automatic via SSTL15 IOSTANDARD
        Misc("SLEW=FAST"),
    ),
]

# Connectors (optional, for future expansion) ----------------------------------------------------

_connectors = [
    # PMOD / carrier connectors can be added here when mapped
]


# Platform -----------------------------------------------------------------------------------------

class Platform(Xilinx7SeriesPlatform):
    default_clk_name   = "clk200"
    default_clk_period = 1e9/200e6  # 5 ns = 200 MHz

    def __init__(self, toolchain="vivado"):
        """
        toolchain: "vivado", "yosys+nextpnr", or "openxc7"
        """
        Xilinx7SeriesPlatform.__init__(self, "xc7a200tfbg484-2", _io, _connectors, toolchain=toolchain)

    def create_programmer(self):
        from litex.build.xilinx import VivadoProgrammer
        from litex.build.openfpgaloader import OpenFPGALoader
        from litex.build.xilinx.yosys_nextpnr import XilinxYosysNextpnrToolchain
        toolchain = self.toolchain
        if isinstance(toolchain, XilinxYosysNextpnrToolchain):
            # yosys+nextpnr or openxc7 flow
            return None  # nextpnr programmer handles it
        else:
            # vivado flow
            return VivadoProgrammer()

    def do_finalize(self, fragment):
        Xilinx7SeriesPlatform.do_finalize(self, fragment)
        self.add_period_constraint(self.lookup_request("clk200", loose=True), 1e9/200e6)

        # DDR3-specific constraints for openxc7/yosys+nextpnr flows
        # VREF for Bank 34 is on DDR3_A[14] = V3 (IO_L6N_T0_VREF_34)
        self.add_platform_command(
            "set_property INTERNAL_VREF 0.750 [get_iobanks 34]"
        )
        # CFGBVS / CONFIG_VOLTAGE for 1.5V DDR3 I/O
        self.add_platform_command(
            "set_property CFGBVS GND [current_design]"
        )
        self.add_platform_command(
            "set_property CONFIG_VOLTAGE 1.5 [current_design]"
        )