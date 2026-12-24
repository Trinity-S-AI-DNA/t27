#!/usr/bin/env python3
# SPDX-License-Identifier: BSD-2-Clause
# Copyright (c) 2024-2025, LiteX contributors. Created for ALINX AX7203 by t27.

"""
ALINX AX7203 LiteX SoC with DDR3 x32 (1 GB) via LiteDRAM A7DDRPHY.

Board:  ALINX AX7203 (core board + carrier)
FPGA:   Xilinx Artix-7 XC7A200T-2FBG484C (xc7a200tfbg484-2)
DDR3:   2x Micron MT41J256M16HA-125 in parallel = x32, 1 GB total (BANK 34/35)
Clocks: 200 MHz differential on R4/T4 (clk200_p/clk200_n)
Reset:  T6 (active LOW, PULLUP)
UART:   CP2102GM on N15 (TX) / P20 (RX) @ 115200 baud
LEDs:   B13, C13, D14, D15 (active LOW)

DDR3 pinout per AX7203 User Manual §2.5:
- Bank 34: Address/Control (A[0:14], BA[0:2], RAS/CAS/WE/S0/ODT/RESET/CKE, CLK_P/CLK_N)
- Bank 35: DQ/DQS/DM (DQ[0:31], DQS_P[0:3], DQS_N[0:3], DM[0:3])
- VREF on DDR3_A[14] = V3 (IO_L6N_T0_VREF_34)
- IOSTANDARD: SSTL15 single-ended, DIFF_SSTL15 for CLK/DQS
- Termination: SLEW=FAST, IN_TERM=UNTUNED_SPLIT_40 on DQ/DQS

Target spec: specs/fpga/ddr3_head_bandwidth.t27
  - sys_clk_freq = 100 MHz (native port 256-bit @ 100 MHz = 3.2 GB/s peak)
  - A7DDRPHY with nphases=4 (DDR3 requires 4 phases)
  - MT41J256M16 module (nrows=32768, ncols=1024, nbanks=8)
  - Rate "1:4" (sys_clk : sys4x = 1:4)
"""

from litex.build.generic_platform import Pins, Subsignal, IOStandard, Misc
from litex.build.xilinx import Xilinx7SeriesPlatform
from litex.gen import Cat, ClockDomain, LiteXModule, Signal
from litex.soc.integration.soc_core import SoCCore, CSRStatus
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

    # DDR3 SDRAM (x32, 1 GB) - Bank 34 (addr/ctrl) + Bank 35 (data)
    ("ddram", 0,
        # Address / Control (Bank 34)
        Subsignal("a", Pins(
            "AA4 AB2 AA5 AB5 AB1 U3 W1 T1 V2 U2 Y1 W2 Y2 U1 V3",
        ), IOStandard("SSTL15")),
        Subsignal("ba", Pins("AA3 Y3 Y4"), IOStandard("SSTL15")),
        Subsignal("ras_n", Pins("V4"), IOStandard("SSTL15")),
        Subsignal("cas_n", Pins("W4"), IOStandard("SSTL15")),
        Subsignal("we_n", Pins("AA1"), IOStandard("SSTL15")),
        Subsignal("cs_n", Pins("AB3"), IOStandard("SSTL15")),  # Single CS for x32 (two x16 chips in parallel, same rank)
        Subsignal("odt", Pins("U5"), IOStandard("SSTL15")),
        Subsignal("reset_n", Pins("W6"), IOStandard("SSTL15")),
        Subsignal("cke", Pins("T5"), IOStandard("SSTL15")),
        # Differential clock (Bank 34)
        Subsignal("clk_p", Pins("R3"), IOStandard("DIFF_SSTL15")),
        Subsignal("clk_n", Pins("R2"), IOStandard("DIFF_SSTL15")),
        # Data / Strobes / Mask (Bank 35)
        Subsignal("dm", Pins("D2 G2 M2 M5"), IOStandard("SSTL15")),
        Subsignal("dq", Pins(
            "C2 G1 A1 F3 B2 F1 B1 E2 H3 G3 H2 H5 J1 J5 K1 H4 "
            "L4 M3 L3 J6 K3 K6 J4 L5 P1 N4 R1 N2 M6 N5 P6 P2"
        ), IOStandard("SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        Subsignal("dqs_p", Pins("E1 K2 M1 P5"), IOStandard("DIFF_SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        Subsignal("dqs_n", Pins("D1 J2 L1 P4"), IOStandard("DIFF_SSTL15"), Misc("IN_TERM=UNTUNED_SPLIT_40")),
        Misc("SLEW=FAST"),
    ),
]


# Platform -----------------------------------------------------------------------------------------

class Platform(Xilinx7SeriesPlatform):
    default_clk_name   = "clk200"
    default_clk_period = 1e9/200e6  # 5 ns = 200 MHz

    def __init__(self, toolchain="vivado"):
        Xilinx7SeriesPlatform.__init__(self, "xc7a200tfbg484-2", _io, toolchain=toolchain)

    def create_programmer(self):
        from litex.build.xilinx import VivadoProgrammer
        from litex.build.xilinx.yosys_nextpnr import XilinxYosysNextpnrToolchain
        toolchain = self.toolchain
        if isinstance(toolchain, XilinxYosysNextpnrToolchain):
            # yosys+nextpnr or openxc7 flow — programmer handled externally (openFPGALoader)
            return None
        else:
            # vivado flow
            return VivadoProgrammer()

    def do_finalize(self, fragment):
        Xilinx7SeriesPlatform.do_finalize(self, fragment)
        self.add_period_constraint(self.lookup_request("clk200", loose=True), 1e9/200e6)

        # DDR3-specific constraints for open flow
        # Bank 34: address/control (SSTL15), Bank 35: DQ/DQS/DM (SSTL15) -- both need VREF
        self.add_platform_command(
            "set_property INTERNAL_VREF 0.750 [get_iobanks 34]"
        )
        self.add_platform_command(
            "set_property INTERNAL_VREF 0.750 [get_iobanks 35]"
        )
        self.add_platform_command(
            "set_property CFGBVS GND [current_design]"
        )
        self.add_platform_command(
            "set_property CONFIG_VOLTAGE 1.5 [current_design]"
        )


# CRG ----------------------------------------------------------------------------------------------

# S7PLL subclass that forces CLKFBOUT_MULT=6 to stay within VCO range.
# Actual board clock is ~205.89 MHz (measured), not 200 MHz nominal.
# With CLKFBOUT_MULT=8: VCO = 205.89 * 8 = 1647 MHz > Artix-7 -2 limit (1600 MHz),
# causing PLL to never lock. With CLKFBOUT_MULT=6: VCO ≈ 1235 MHz, within spec (800-1600 MHz).
class _S7PLLFixed(S7PLL):
    def compute_config(self):
        # Exclude CLKFBOUT_MULT >= 8: VCO = 205.89 * 8 = 1647 MHz is too close to
        # the Artix-7 -2 limit and PLL never locks on hardware. CLKFBOUT_MULT=6
        # gives VCO ≈ 1235 MHz, comfortably within spec (800-1600 MHz).
        orig_frange = self.clkfbout_mult_frange
        self.clkfbout_mult_frange = (orig_frange[0], 8)  # mult in [2, 7]
        config = super().compute_config()
        self.clkfbout_mult_frange = orig_frange
        return config


class _CRG(LiteXModule):
    def __init__(self, platform, sys_clk_freq):
        self.rst          = Signal()
        self.cd_sys       = ClockDomain()
        self.cd_sys4x     = ClockDomain()
        self.cd_sys4x_dqs = ClockDomain()
        self.cd_idelay    = ClockDomain()

        # PLL
        self.pll = pll = _S7PLLFixed(speedgrade=-2)
        self.locked = Signal()
        self.comb += self.locked.eq(pll.locked)
        # PLL lock status as CSR (readable via JTAG with litex_server)
        self.csr_pll_locked = CSRStatus(1)
        self.comb += self.csr_pll_locked.status.eq(pll.locked)
        self.comb += pll.reset.eq(~platform.request("cpu_reset") | self.rst)
        pll.register_clkin(platform.request("clk200"), 200e6)
        pll.create_clkout(self.cd_sys,       sys_clk_freq)         # 100 MHz
        pll.create_clkout(self.cd_sys4x,     4*sys_clk_freq)       # 400 MHz
        pll.create_clkout(self.cd_sys4x_dqs, 4*sys_clk_freq, phase=90)  # 400 MHz, 90 deg phase
        pll.create_clkout(self.cd_idelay,    200e6)                # 200 MHz for IDELAYCTRL
        platform.add_false_path_constraints(self.cd_sys.clk, pll.clkin)

        # IDELAYCTRL
        self.idelayctrl = S7IDELAYCTRL(self.cd_idelay)


# SoC ----------------------------------------------------------------------------------------------

class BaseSoC(SoCCore):
    def __init__(self, sys_clk_freq=100e6, **kwargs):
        platform = Platform(toolchain=kwargs.get("toolchain", "vivado"))

        # SoCCore - use standard variant to avoid microcode not supported error
        # integrated_rom_size adds a ROM at 0x00000000 for CPU reset vector
        SoCCore.__init__(self, platform,
            clk_freq=sys_clk_freq,
            cpu_type="vexriscv",
            cpu_variant="standard",
            uart_name="serial",
            ident="AX7203 DDR3 LiteX SoC",
            with_csr=True,
            with_jtagbone=True,
            with_uart=True,
            integrated_rom_size=0x10000,  # 64 KB ROM at 0x00000000 for reset vector + BIOS
            **kwargs)

        # CRG
        self.crg = _CRG(platform, sys_clk_freq)

        # DDR3 PHY (Artix-7 HR banks lack ODELAYE2, write leveling disabled; nphases=4 for DDR3)
        self.ddrphy = s7ddrphy.A7DDRPHY(
            platform.request("ddram"),
            memtype="DDR3",
            nphases=4,
            sys_clk_freq=sys_clk_freq,
            with_odelay=False,
        )

        # DDR3 Module: MT41J256M16 (x16) x2 = x32, 1 GB total
        # Configure 2 modules in parallel for 32-bit data width
        # The PHY automatically detects 32-bit from pad count (32 DQ lines)
        self.add_sdram("sdram",
            phy=self.ddrphy,
            module=MT41J256M16(sys_clk_freq, "1:4"),
            l2_cache_size=8192,
        )

        # LEDs:
        # LedChaser on D14/D15 (user_led 2/3) - blink during normal operation
        # Direct drive on B13/C13 (user_led 0/1) for reset/idle state
        led_chaser_pads = Cat(
            platform.request("user_led", 2),
            platform.request("user_led", 3),
        )
        self.leds = LedChaser(
            pads=led_chaser_pads,
            sys_clk_freq=sys_clk_freq
        )

        # LED behavior during power-on/reset:
        # LEDs are active LOW (0 = on).
        # B13 (user_led 0) = ON during reset state (crg.rst OR cpu_reset button pressed)
        # C13 (user_led 1) = ON when PLL is locked (clocks running)
        # D14/D15 (user_led 2/3) = LedChaser (blinks during normal operation)
        cpu_reset = platform.lookup_request("cpu_reset")
        self.comb += [
            platform.request("user_led", 0).eq(~(self.crg.rst | cpu_reset)),  # ON during reset
            platform.request("user_led", 1).eq(~self.crg.locked),             # ON when PLL locked
        ]



# Build --------------------------------------------------------------------------------------------

def main():
    import argparse
    parser = argparse.ArgumentParser(description="ALINX AX7203 DDR3 LiteX SoC")
    parser.add_argument("--build", action="store_true", help="Build bitstream")
    parser.add_argument("--load",  action="store_true", help="Load bitstream to SRAM")
    parser.add_argument("--output-dir", default="build/fpga/alinx_ax7203_ddr3", help="Build output directory")
    parser.add_argument("--toolchain", default="yosys+nextpnr", help="Toolchain to use (default: yosys+nextpnr)")
    parser.add_argument("--sys-clk-freq", default=100e6, type=float, help="System clock frequency in Hz (default: 100e6)")
    args = parser.parse_args()

    soc = BaseSoC(sys_clk_freq=int(args.sys_clk_freq), toolchain=args.toolchain)
    builder = Builder(soc, output_dir=args.output_dir, compile_gateware=True, compile_software=True)

    if args.build:
        builder.build(run=True)

    if args.load:
        prog = soc.platform.create_programmer()
        bitstream = f"{args.output_dir}/gateware/alinx_ax7203_ddr3.bit"
        prog.load_bitstream(bitstream)


if __name__ == "__main__":
    main()
