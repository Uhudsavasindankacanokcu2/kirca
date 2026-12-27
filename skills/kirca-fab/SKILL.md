---
name: kirca-fab
description: Export verified KiCad 8 .kicad_pcb boards, RS-274X Gerber + Excellon drill + BOM + CPL fabrication ZIP archives, and dimensioned SVG blueprints from .kirc specs.
---

# kirca-fab

Use this workflow when turning a verified `.kirc` board into fab-ready manufacturing artifacts.

## Fabrication gate

1. Always pass `--strict` so `kirca` exits with code `3` if any SPICE `assert` contract, courtyard clearance, board outline keepout, IPC-2221 copper ampacity, or SMD package power rating fails.
2. Emit all fabrication deliverables in one pass:
   ```bash
   kirca eval board.kirc --strict --render preview.png --draw blueprint.svg --kicad board.kicad_pcb --fab fab-gerbers.zip --netlist circuit.cir
   ```
3. Verify the archive contains `F_Cu.gbr`, `B_Cu.gbr`, `Edge_Cuts.gbr`, `drill.drl`, `bom.csv`, and `cpl.csv`, and inspect `preview.png` before uploading to a PCB fab house.
