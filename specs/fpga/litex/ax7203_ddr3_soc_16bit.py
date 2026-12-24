#!/usr/bin/env python3
# SPDX-License-Identifier: BSD-2-Clause
# Copyright (c) 2024-2025, LiteX contributors. Created for ALINX AX7203 by t27.

"""
ALINX AX7203 LiteX SoC with DDR3 x16 (512 MB) via LiteDRAM A7DDRPHY.

Board:  ALINX AX7203 (core board + carrier)
FPGA:   Xilinx Artix-7 XC7A200T-2FBG484C (xc7a200tfbg484-2)
DDR3:   1x Micron MT41J256M16HA-125 = x16, 512 MB total (BANK 34/35)
Clocks: 200 MHz differential on R4/T4 (clk200_p/clk200_n)
Reset:  T6 (active LOW, PULLUP)
UART:   CP2102GM on N15 (TX) / P20 (RX) @ 115200 baud
LEDs:   B13, C13, D14, D15 (active LOW)

DDR3 pinout per AX7203 User Manual §2.5:
- Bank 34: Address/Control (A[0:14], BA[0:2], RAS/CAS/WE/S0/ODT/RESET/CKE, CLK_P/CLK_N)
- Bank 35: DQ/DQS/DM (DQ[0:15], DQS_P[0:1], DQS_N[0:1], DM[0:1])
- VREF on DDR3_A[14] = V3 (IO_L6N_T0_VREF_34)
- IOSTANDARD: SSTL15 single-ended, DIFF_SSTL15 for CLK/DQS
- Termination: SLEW=FAST, IN_TERM=UNTUNED_SPLIT_40 on DQ/DQS

Target spec: specs/fpga/ddr3_head_bandwidth.t27
  - sys_clk_freq = 100 MHz (native port 128-bit @ 100 MHz = 1.6 GB/s peak)
  - A7DDRPHY with nphases=4 (DDR3 requires 4 phases)
  - MT41J256M16 module (nrows=32768, ncols=1024, nbanks=8)
  - Rate "1:4" (sys_clk : sys4x = 1:4)
"""

from litex.build.generic_platform import Pins, Subsignal, IOStandard, Misc
from litex.build.xilinx import Xilinx7SeriesPlatform
from litex.gen import ClockDomain, LiteXModule, Signal, ClockSignal
from migen import If
from litex.soc.integration.soc_core import SoCCore
from litex.soc.integration.builder import Builder
from litex.soc.cores.clock import S7PLL, S7IDELAYCTRL
from litex.soc.cores.led import LedChaser
from litedram.modules import MT41J256M16
from litedram.phy import s7ddrphy


# IOs ----------------------------------------------------------------------------------------------

_io = [
    # 200 MHz differential clock (sys_clk input)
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

    # DDR3 SDRAM (x16, 512 MB) - Bank 34 (addr/ctrl) + Bank 35 (data)
    # Only use first x16 chip pins (lower half of x32)
    ("ddram", 0,
        # Address / Control (Bank 34) - same for x16 and x32
        Subsignal("a", Pins(
            "AA4 AB2 AA5 AB5 AB1 U3 W1 T1 V2 U2 Y1 W2 Y2 U1 V3",
        ), IOStandard("SSTL15")),
        Subsignal("ba", Pins("AA3 Y3 Y4"), IOStandard("SSTL15")),
        Subsignal("ras_n", Pins("V4"), IOStandard("SSTL15")),
        Subsignal("cas_n", Pins("W4"), IOStandard("SSTL15")),
        Subsignal("we_n", Pins("AA1"), IOStandard("SSTL15")),
        Subsignal("cs_n", Pins("AB3"), IOStandard("SSTL15")),
        Subsignal("odt", Pins("U5"), IOStandard("SSTL15")),
        Subsignal("reset_n", Pins("W6"), IOStandard("SSTL15")),
        Subsignal("cke", Pins("T5"), IOStandard("SSTL15")),
        # Differential clock (Bank 34)
        Subsignal("clk_p", Pins("R3"), IOStandard("DIFF_SSTL15")),
        Subsignal("clk_n", Pins("R2"), IOStandard("DIFF_SSTL15")),
        # DM (Bank 35) - only first 2 bits for x16
        Subsignal("dm", Pins("D2 G2"), IOStandard("SSTL15")),
        # DQ (Bank 35) - only first 16 bits for x16
        Subsignal("dq", Pins(
            "C2 G1 A1 F3 B2 F1 B1 E2 H3 G3 H2 H5 J1 J5 K1 H4"
        ), IOStandard("SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        # DQS (Bank 35) - only first 2 pairs for x16
        Subsignal("dqs_p", Pins("E1 K2"), IOStandard("DIFF_SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        Subsignal("dqs_n", Pins("D1 J2"), IOStandard("DIFF_SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        Misc("SLEW=FAST"),
    ),
]


# Platform -----------------------------------------------------------------------------------------

class Platform(Xilinx7SeriesPlatform):
    default_clk_name   = "clk200"
    default_clk_period = 1e9/200e6

    def __init__(self, toolchain="yosys+nextpnr"):
        Xilinx7SeriesPlatform.__init__(self, "xc7a200tfbg484-2", _io, toolchain=toolchain)

    def create_programmer(self):
        from litex.build.openocd import OpenOCDProgrammer
        return OpenOCDProgrammer("openocd_xc7_ft232.cfg", "bscan_spi_xc7a200t.bit")


# CRG ----------------------------------------------------------------------------------------------

class _CRG(LiteXModule):
    def __init__(self, platform, sys_clk_freq, with_idelayctrl=False):
        self.cd_sys       = ClockDomain()
        self.cd_sys4x     = ClockDomain()
        self.cd_sys4x_dqs = ClockDomain()
        self.cd_idelay    = ClockDomain()
        self.cd_por       = ClockDomain(reset_less=True)

        # Power On Reset
        por_count = Signal(16, reset=2**16-1)
        por_done  = Signal()
        self.comb += self.cd_por.clk.eq(ClockSignal())
        self.comb += por_done.eq(por_count == 0)
        self.sync.por += If(~por_done, por_count.eq(por_count - 1))

        # PLL
        self.pll = pll = S7PLL(speedgrade=-2)
        self.comb += pll.reset.eq(~por_done | ~platform.request("cpu_reset"))
        pll.register_clkin(platform.request("clk200"), 200e6)
        pll.create_clkout(self.cd_sys,       sys_clk_freq)
        pll.create_clkout(self.cd_sys4x,     4*sys_clk_freq)
        pll.create_clkout(self.cd_sys4x_dqs, 4*sys_clk_freq, phase=90)
        pll.create_clkout(self.cd_idelay,    200e6)

        # IDELAYCTRL
        if with_idelayctrl:
            self.idelayctrl = S7IDELAYCTRL(self.cd_idelay)


# BaseSoC ------------------------------------------------------------------------------------------

class BaseSoC(SoCCore):
    def __init__(self, sys_clk_freq=100e6, toolchain="yosys+nextpnr", **kwargs):
        platform = Platform(toolchain=toolchain)

        # SoCCore ----------------------------------------------------------------------------------
        kwargs["cpu_type"] = None
        kwargs["with_uart"] = False
        kwargs["with_timer"] = False
        SoCCore.__init__(self, platform, sys_clk_freq,
            ident="LiteX SoC on ALINX AX7203 (DDR3 x16)",
            ident_version=True,
            **kwargs)

        # CRG --------------------------------------------------------------------------------------
        self.crg = _CRG(platform, sys_clk_freq, with_idelayctrl=True)

        # DDR3 SDRAM -------------------------------------------------------------------------------
        if not self.integrated_main_ram_size:
            self.ddrphy = s7ddrphy.A7DDRPHY(
                platform.request("ddram"),
                sys_clk_freq=sys_clk_freq,
                nphases=4,
            )
            self.add_sdram("sdram",
                phy=self.ddrphy,
                module=MT41J256M16(sys_clk_freq, "1:4"),
                size=0x20000000,  # 512 MB (1x MT41J256M16 = 256M x 16 = 512 MB)
                l2_cache_size=8192,
                l2_cache_min_data_width=128,
            )

        # LEDs -------------------------------------------------------------------------------------
        self.leds = LedChaser(
            pads=platform.request_all("user_led"),
            sys_clk_freq=sys_clk_freq
        )


# Build --------------------------------------------------------------------------------------------

def main():
    import argparse
    parser = argparse.ArgumentParser(description="ALINX AX7203 DDR3 x16 LiteX SoC")
    parser.add_argument("--build", action="store_true", help="Build bitstream")
    parser.add_argument("--load",  action="store_true", help="Load bitstream to SRAM")
    parser.add_argument("--output-dir", default="build/fpga/alinx_ax7203_ddr3_16bit", help="Build output directory")
    parser.add_argument("--toolchain", default="yosys+nextpnr", help="Toolchain to use (default: yosys+nextpnr)")
    args = parser.parse_args()

    soc = BaseSoC(toolchain=args.toolchain)
    builder = Builder(soc, output_dir=args.output_dir, compile_gateware=True, compile_software=False)

    if args.build:
        builder.build(run=True)

    if args.load:
        prog = soc.platform.create_programmer()
        bitstream = f"{args.output_dir}/gateware/alinx_ax7203_ddr3_16bit.bit"
        prog.load_bitstream(bitstream)


if __name__ == "__main__":
    main()