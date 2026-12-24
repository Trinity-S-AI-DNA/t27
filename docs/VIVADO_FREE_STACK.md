# Vivado-Free FPGA Vertical Stack (`.t27`)

**STATUS:** `VIVADO_BLOCKED_T27_STACK_GO` — Vivado заблокирован Xilinx entitlement, стек на `.t27` продолжает развиваться без него.

**GOAL:** Verified Artix-7-compatible artifacts without Xilinx entitlement.  
**Scope:** spec → t27c → Verilog → yosys → iverilog → B-ESTIMATE evidence → optional vendor-free PnR → TVF/board artifact.

---

## Почему Vivado-free

| Элемент | Статус |
|---|---|
| Установщик Vivado 2024.2.2 на w3070 | Есть (319 МБ, `/home/t27ssh/vivado_inst/`) |
| Место на диске w3070 | 873 ГБ свободно |
| Auth к Xilinx | Проходит (admin@t27.ai) |
| Download link `xilinx.entitlenow.com` | ❌ `BadRequest` |
| `AuthTokenGen` | Требует интерактивную консоль, не работает по SSH |
| Вывод | **Не наш баг — внешняя зависимость Xilinx entitlement** |

Решение: не ждать Xilinx, а собрать стек, который не требует Vivado для синтеза, верификации и evidence. Vivado нужен только для финального bitstream и программирования платы — это отдельный, изолированный блок.

---

## Вертикальный стек

```
.t27 spec
   ↓
t27c / t27c_lite
   ↓
Verilog RTL
   ↓
yosys synthesis (Artix-7 target)
   ↓
Artix-7 netlist + constraints (XDC, missing)
   ↓
iverilog simulation
   ↓
B-ESTIMATE evidence (JSON + manifest)
   ↓
optional: nextpnr / vendor-free PnR
   ↓
TVF / board artifact
```

---

## Что уже есть (инвентаризация в `fpga/stack/inventory.json`)

| Слой | Артефакт | Статус |
|---|---|---|
| Spec | `specs/fpga/` (83 файла), `specs/ternary/` (70 файла) | ✅ Доступно |
| Compiler | `t27c_lite.py` (668 строк) | ✅ Доступно |
| RTL output | `fpga/stack/rtl/counter.v`, `fir4.v` | ✅ Доступно |
| Synthesis | yosys 0.52 (CI), `synth_xilinx -family xc7` | ✅ CI зелёный |
| Simulation | iverilog | ✅ CI зелёный |
| Constraints | `.xdc` | ❌ Отсутствуют |
| PnR | nextpnr / альтернатива | ❌ Не интегрировано |
| Bitstream | Vivado | 🔴 Заблокировано entitlement |
| B-ESTIMATE reporter | `specs/fpga/bestimate_stat.t27` | ✅ 5/5 тестов, 0 vacuous |
| Evidence JSON | `fpga/stack/results/*.bestimate.json` (4 дизайна) | ✅ Доступно |
| Manifest | `ARTIFACT_MANIFEST.txt` (654 файлов) | ✅ G4: 0 mismatches |
| Регрессия G1–G5 | `scripts/regress_all.sh` | ✅ ALL PASS |
| CI workflow | `.github/workflows/regress.yml` | ✅ Run #7 success |
| Known issues | `KNOWN_ISSUES.md` (43 BLOCKED specs) | ✅ Классифицировано, не регрессия |

## Реальные числа (ESTIMATE, из `.t27` репортёра)

| Дизайн | LUT | FF | DSP | BRAM | Cells |
|---|---|---|---|---|---|
| counter | 0 | 32 | 0 | 0 | 109 |
| fir4 | 17 | 34 | 4 | 0 | 163 |
| dot27_top | 186 | 0 | 0 | 0 | 358 |
| comb_ternary_dot_top | 191 | 0 | 0 | 0 | 370 |

---

## Что можно делать без Vivado (честно)

- ✅ Парсинг и компиляция `.t27` спецификаций
- ✅ Yosys синтез с целью Artix-7 (`synth_xilinx -family xc7`)
- ✅ Iverilог симуляция и верификация
- ✅ Timing/area оценки (B-ESTIMATE)
- ✅ Генерация netlist
- ✅ Evidence JSON + манифест с хешами

## Что нельзя гарантировать без Vivado

- ❌ Финальный Xilinx bitstream
- ❌ Официальная Xilinx implementation
- ❌ Программирование платы через Vivado

---

## План milestones

| Milestone | Цель | Артефакт | Статус |
|---|---|---|---|
| M0 | Инвентаризация FPGA-наработок | `docs/VIVADO_FREE_STACK.md`, `fpga/stack/inventory.json` | ✅ Готово |
| M1 | Единый Makefile flow | `make fpga-all` | ⏳ |
| M2 | Artix-7 constraints | `.xdc` файл | ⏳ |
| M3 | Yosys Artix-7 synthesis | netlist + stat | ✅ Работает |
| M4 | Iverilog verification | testbench + PASS | ✅ Работает |
| M5 | B-ESTIMATE integration | JSON evidence | ✅ Работает |
| M6 | Альтернативный PnR | nextpnr feasibility | ⏳ |
| M7 | Board-side план | Что возможно без Vivado | ⏳ |
| M8 | TVF bridge | Экспорт в существующий TVF | ⏳ |

---

## First task: M0 —完成 (completed)

Выполнено:
1. `fpga/stack/inventory.json` — полная инвентаризация всех слоёв, артефактов, bloqueров и пропущенных звеньев.
2. `docs/VIVADO_FREE_STACK.md` — этот документ.
3. Все существующие артефакты классифицированы; зависимости от Vivado изолированы в слоях bitstream и board programming.
4. Путь yosys/iverilog отражён в Makefile и CI workflow.
5. Нет主張 bitstream без реального flow.

---

## Как подавать на встрече

> «Vivado заблокирован Xilinx entitlement — сервер отдаёт BadRequest на downloadlink, AuthTokenGen требует консоль. Мы не останавливаемся: строим Vivado-free вертикальный стек на `.t27`. Spec, компиляция, yosys-синтез, iverilog-верификация и B-ESTIMATE evidence уже работают и зелёные в CI. Осталось закрыть XDC constraints, альтернативный PnR и board-side путь. Финальный bitstream без Vivado не гарантируем — это честно.»

```text
STATUS: VIVADO_BLOCKED_T27_STACK_GO
GOAL: Vivado-free FPGA vertical stack
NEXT: M1 make fpga-all -> M2 xdc constraints -> M6 nextpnr feasibility
LOOP_STATUS: CONTINUE
```
