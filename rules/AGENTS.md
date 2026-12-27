# kirca hardware verification workflow

When designing, modifying, or verifying electronic circuits and 2-layer PCBs:

1. **Write declarative `.kirc` specs with inline `assert` contracts:** run `kirca eval board.kirc --strict` (or MCP `kirca_eval`) to verify SPICE DC/transient/AC behavior, 2-layer A* routing (`0` unrouted), IPC-2221 copper trace ampacity, and SMD package thermal ratings in milliseconds.
2. **Import existing SPICE netlists:** run `kirca import circuit.cir -o board.kirc` (or `kirca_import_spice`) to generate an auto-placed, routable `.kirc` board spec from standard SPICE.
3. **Inspect visually before fab:** pass `--render studio.png --draw blueprint.svg` to inspect the 4-panel studio output (photorealistic top PCB, 2.5D isometric board, SPICE oscilloscope/Bode, and copper thermal X-Ray) without requiring a GPU or KiCad GUI.
4. **Export manufacturing artifacts only after all contracts pass:** pass `--fab fab-gerbers.zip --kicad board.kicad_pcb --strict` so exit code `3` blocks fabrication on any DRC or SPICE contract failure.
