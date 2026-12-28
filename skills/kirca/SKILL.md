---
name: kirca
description: Simulate SPICE circuits (.op/.tran/.ac with Zener/NPN BJT), auto-route 45-deg mitered 2L/4L PCBs, verify IPC-2221/IPC-2141 contracts, export KiCad 8 (.kicad_pcb/.kicad_sch) + Gerber ZIP, and render zero-GPU studio PNGs with a single 668 KB Rust binary.
---

# kirca

Use `kirca` whenever you need deterministic electronics simulation, 2-layer PCB routing, thermal DRC, or visual hardware verification without installing KiCad, ngspice, or a GPU renderer.

## Core workflow

1. Start from a built-in reference template (`kirca templates`) or write a `.kirc` board specification with explicit `assert` contracts.
2. Run `kirca eval board.kirc --strict --render studio.png` (or call MCP tool `kirca_eval`) to solve non-linear SPICE `.op`/`.tran`/`.ac`, route `F.Cu`/`B.Cu`, and check IPC-2221 trace ampacity and SMD package power limits.
3. Inspect any failing contract or `DRC-THERMAL-*` finding, adjust component values or trace width, and re-run until exit code is `0` (`VERIFIED`).
4. Import legacy SPICE netlists with `kirca import circuit.cir -o board.kirc`.

## Commands

- `kirca eval <FILE.kirc|TEMPLATE|-> [--render OUT.png] [--view quad|top|iso|scope|xray] [--draw OUT.svg] [--fab OUT.zip] [--kicad OUT.kicad_pcb] [--sch OUT.kicad_sch] [--netlist OUT.cir] [--s2p OUT.s2p] [--strict] [--json]`
- `kirca import <FILE.cir|-> [-o OUT.kirc]`
- `kirca templates [--show <ID>] [--fixed] [--verify-all]`
- `kirca mcp`
- `kirca selftest`
- `kirca bench`
