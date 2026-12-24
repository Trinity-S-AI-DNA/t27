# SPDX-License-Identifier: Apache-2.0
# ALINX AX7203 DDR3 x32 pin constraints — derived from AX7203 User Manual §2.5
# 2× Micron MT41J256M16HA-125 in parallel = x32, 1 GB total (BANK 34/35)
# This file supersedes ax7203_ddr3.xdc (wrong: 8-bit wide, wrong pins)

# System Clock & Reset
# 200 MHz differential clock on R4/T4
set_property -dict { PACKAGE_PIN R4 IOSTANDARD LVDS_25 } [get_ports { clk200_p }]
set_property -dict { PACKAGE_PIN T4 IOSTANDARD LVDS_25 } [get_ports { clk200_n }]
create_clock -period 5.000 -name sys_clk -waveform {0.000 2.500} [get_ports { clk200_p }]

# Active-LOW reset button (T6)
set_property -dict { PACKAGE_PIN T6 IOSTANDARD LVCMOS33 } [get_ports { cpu_reset_n }]

# User LEDs (active LOW)
set_property -dict { PACKAGE_PIN B13 IOSTANDARD LVCMOS33 } [get_ports { led[0] }]
set_property -dict { PACKAGE_PIN C13 IOSTANDARD LVCMOS33 } [get_ports { led[1] }]
set_property -dict { PACKAGE_PIN D14 IOSTANDARD LVCMOS33 } [get_ports { led[2] }]
set_property -dict { PACKAGE_PIN D15 IOSTANDARD LVCMOS33 } [get_ports { led[3] }]

# UART (CP2102GM)
# TX = FPGA output on N15, RX = FPGA input on P20
set_property -dict { PACKAGE_PIN N15 IOSTANDARD LVCMOS33 } [get_ports { uart_tx }]
set_property -dict { PACKAGE_PIN P20 IOSTANDARD LVCMOS33 } [get_ports { uart_rx }]

# DDR3 SDRAM x32 (1 GB) — Bank 34 (addr/ctrl) + Bank 35 (data)
# IOSTANDARD: SSTL15 single-ended, DIFF_SSTL15 for CLK/DQS
# VREF on Bank 34 = 0.75V (DDR3_A[14] = V3, IO_L6N_T0_VREF_34)
# Termination: SLEW=FAST, IN_TERM=UNTUNED_SPLIT_40 on DQ/DQS

# Bank 34: Address / Control
# A[0:14] (15 bits)
set_property -dict { PACKAGE_PIN AA4 IOSTANDARD SSTL15 } [get_ports { ddram_a[0]  }]
set_property -dict { PACKAGE_PIN AB2 IOSTANDARD SSTL15 } [get_ports { ddram_a[1]  }]
set_property -dict { PACKAGE_PIN AA5 IOSTANDARD SSTL15 } [get_ports { ddram_a[2]  }]
set_property -dict { PACKAGE_PIN AB5 IOSTANDARD SSTL15 } [get_ports { ddram_a[3]  }]
set_property -dict { PACKAGE_PIN AB1 IOSTANDARD SSTL15 } [get_ports { ddram_a[4]  }]
set_property -dict { PACKAGE_PIN U3  IOSTANDARD SSTL15 } [get_ports { ddram_a[5]  }]
set_property -dict { PACKAGE_PIN W1  IOSTANDARD SSTL15 } [get_ports { ddram_a[6]  }]
set_property -dict { PACKAGE_PIN T1  IOSTANDARD SSTL15 } [get_ports { ddram_a[7]  }]
set_property -dict { PACKAGE_PIN V2  IOSTANDARD SSTL15 } [get_ports { ddram_a[8]  }]
set_property -dict { PACKAGE_PIN U2  IOSTANDARD SSTL15 } [get_ports { ddram_a[9]  }]
set_property -dict { PACKAGE_PIN Y1  IOSTANDARD SSTL15 } [get_ports { ddram_a[10] }]
set_property -dict { PACKAGE_PIN W2  IOSTANDARD SSTL15 } [get_ports { ddram_a[11] }]
set_property -dict { PACKAGE_PIN Y2  IOSTANDARD SSTL15 } [get_ports { ddram_a[12] }]
set_property -dict { PACKAGE_PIN U1  IOSTANDARD SSTL15 } [get_ports { ddram_a[13] }]
set_property -dict { PACKAGE_PIN V3  IOSTANDARD SSTL15 } [get_ports { ddram_a[14] }]

# Bank 34: BA[0:2] (3 bits)
set_property -dict { PACKAGE_PIN AA3 IOSTANDARD SSTL15 } [get_ports { ddram_ba[0] }]
set_property -dict { PACKAGE_PIN Y3  IOSTANDARD SSTL15 } [get_ports { ddram_ba[1] }]
set_property -dict { PACKAGE_PIN Y4  IOSTANDARD SSTL15 } [get_ports { ddram_ba[2] }]

# Bank 34: Control signals
set_property -dict { PACKAGE_PIN V4  IOSTANDARD SSTL15 } [get_ports { ddram_ras_n }]
set_property -dict { PACKAGE_PIN W4  IOSTANDARD SSTL15 } [get_ports { ddram_cas_n }]
set_property -dict { PACKAGE_PIN AA1 IOSTANDARD SSTL15 } [get_ports { ddram_we_n  }]
set_property -dict { PACKAGE_PIN AB3 IOSTANDARD SSTL15 } [get_ports { ddram_cs_n  }]
set_property -dict { PACKAGE_PIN U5  IOSTANDARD SSTL15 } [get_ports { ddram_odt   }]
set_property -dict { PACKAGE_PIN W6  IOSTANDARD SSTL15 } [get_ports { ddram_reset_n }]
set_property -dict { PACKAGE_PIN T5  IOSTANDARD SSTL15 } [get_ports { ddram_cke   }]

# Bank 34: Differential clock
set_property PACKAGE_PIN R3 [get_ports { ddram_clk_p }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_clk_p }]
set_property PACKAGE_PIN R2 [get_ports { ddram_clk_n }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_clk_n }]

# Bank 35: Data bus (32 bits) DQ[0:31]
set_property -dict { PACKAGE_PIN C2 IOSTANDARD SSTL15 } [get_ports { ddram_dq[0]  }]
set_property -dict { PACKAGE_PIN G1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[1]  }]
set_property -dict { PACKAGE_PIN A1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[2]  }]
set_property -dict { PACKAGE_PIN F3 IOSTANDARD SSTL15 } [get_ports { ddram_dq[3]  }]
set_property -dict { PACKAGE_PIN B2 IOSTANDARD SSTL15 } [get_ports { ddram_dq[4]  }]
set_property -dict { PACKAGE_PIN F1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[5]  }]
set_property -dict { PACKAGE_PIN B1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[6]  }]
set_property -dict { PACKAGE_PIN E2 IOSTANDARD SSTL15 } [get_ports { ddram_dq[7]  }]
set_property -dict { PACKAGE_PIN H3 IOSTANDARD SSTL15 } [get_ports { ddram_dq[8]  }]
set_property -dict { PACKAGE_PIN G3 IOSTANDARD SSTL15 } [get_ports { ddram_dq[9]  }]
set_property -dict { PACKAGE_PIN H2 IOSTANDARD SSTL15 } [get_ports { ddram_dq[10] }]
set_property -dict { PACKAGE_PIN H5 IOSTANDARD SSTL15 } [get_ports { ddram_dq[11] }]
set_property -dict { PACKAGE_PIN J1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[12] }]
set_property -dict { PACKAGE_PIN J5 IOSTANDARD SSTL15 } [get_ports { ddram_dq[13] }]
set_property -dict { PACKAGE_PIN K1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[14] }]
set_property -dict { PACKAGE_PIN H4 IOSTANDARD SSTL15 } [get_ports { ddram_dq[15] }]
set_property -dict { PACKAGE_PIN L4 IOSTANDARD SSTL15 } [get_ports { ddram_dq[16] }]
set_property -dict { PACKAGE_PIN M3 IOSTANDARD SSTL15 } [get_ports { ddram_dq[17] }]
set_property -dict { PACKAGE_PIN L3 IOSTANDARD SSTL15 } [get_ports { ddram_dq[18] }]
set_property -dict { PACKAGE_PIN J6 IOSTANDARD SSTL15 } [get_ports { ddram_dq[19] }]
set_property -dict { PACKAGE_PIN K3 IOSTANDARD SSTL15 } [get_ports { ddram_dq[20] }]
set_property -dict { PACKAGE_PIN K6 IOSTANDARD SSTL15 } [get_ports { ddram_dq[21] }]
set_property -dict { PACKAGE_PIN J4 IOSTANDARD SSTL15 } [get_ports { ddram_dq[22] }]
set_property -dict { PACKAGE_PIN L5 IOSTANDARD SSTL15 } [get_ports { ddram_dq[23] }]
set_property -dict { PACKAGE_PIN P1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[24] }]
set_property -dict { PACKAGE_PIN N4 IOSTANDARD SSTL15 } [get_ports { ddram_dq[25] }]
set_property -dict { PACKAGE_PIN R1 IOSTANDARD SSTL15 } [get_ports { ddram_dq[26] }]
set_property -dict { PACKAGE_PIN N2 IOSTANDARD SSTL15 } [get_ports { ddram_dq[27] }]
set_property -dict { PACKAGE_PIN M6 IOSTANDARD SSTL15 } [get_ports { ddram_dq[28] }]
set_property -dict { PACKAGE_PIN N5 IOSTANDARD SSTL15 } [get_ports { ddram_dq[29] }]
set_property -dict { PACKAGE_PIN P6 IOSTANDARD SSTL15 } [get_ports { ddram_dq[30] }]
set_property -dict { PACKAGE_PIN P2 IOSTANDARD SSTL15 } [get_ports { ddram_dq[31] }]

# Bank 35: Data Strobes (DQS) - 4 DQS pairs for x32
set_property PACKAGE_PIN E1 [get_ports { ddram_dqs_p[0] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_p[0] }]
set_property PACKAGE_PIN D1 [get_ports { ddram_dqs_n[0] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_n[0] }]
set_property PACKAGE_PIN K2 [get_ports { ddram_dqs_p[1] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_p[1] }]
set_property PACKAGE_PIN J2 [get_ports { ddram_dqs_n[1] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_n[1] }]
set_property PACKAGE_PIN M1 [get_ports { ddram_dqs_p[2] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_p[2] }]
set_property PACKAGE_PIN L1 [get_ports { ddram_dqs_n[2] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_n[2] }]
set_property PACKAGE_PIN P5 [get_ports { ddram_dqs_p[3] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_p[3] }]
set_property PACKAGE_PIN P4 [get_ports { ddram_dqs_n[3] }]
set_property IOSTANDARD DIFF_SSTL15 [get_ports { ddram_dqs_n[3] }]

# Bank 35: Data Mask (DM) - 4 DM lines for x32
set_property -dict { PACKAGE_PIN D2 IOSTANDARD SSTL15 } [get_ports { ddram_dm[0] }]
set_property -dict { PACKAGE_PIN G2 IOSTANDARD SSTL15 } [get_ports { ddram_dm[1] }]
set_property -dict { PACKAGE_PIN M2 IOSTANDARD SSTL15 } [get_ports { ddram_dm[2] }]
set_property -dict { PACKAGE_PIN M5 IOSTANDARD SSTL15 } [get_ports { ddram_dm[3] }]

# SLEW=FAST on all DDR3 pins
set_property SLEW FAST [get_ports { ddram_a[*] ddram_ba[*] ddram_ras_n ddram_cas_n ddram_we_n ddram_cs_n ddram_odt ddram_reset_n ddram_cke ddram_clk_p ddram_clk_n ddram_dq[*] ddram_dqs_p[*] ddram_dqs_n[*] ddram_dm[*] }]