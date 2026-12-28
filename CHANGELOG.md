# Changelog

## 2.0.0 - 2026-12-28

- 45-degree mitered PCB trace routing (`miter_traces_45deg`) replacing raw 90-degree Manhattan bends across all 2-layer and 4-layer boards.
- IPC-2141 microstrip characteristic impedance `Z0` calculation (`z0_ohm()` inline contract function, printed in CLI/studio headers).
- Native SPICE reverse-breakdown Zener diode (`zener(...)`) and Ebers-Moll NPN BJT (`npn(...)` / `bjt_npn(...)`) models, plus 8th reference template `bjt-zener-regulator`.
- KiCad 8 Schematic (`.kicad_sch`) exporter (`--sch OUT.kicad_sch`, MCP `kicad_sch`, WASM `kirca_wasm_kicad_sch`, and `.kicad_sch` download in live WebAssembly Studio).
- Photorealistic studio PNG overhaul: crisp mixed-case anti-aliased typography, FR-4 weave texture, embossed F.Cu specular copper tracks, metallic gull-wing IC leads, diode/Zener cathode polarity bars, multi-ring plated vias, and dual-trace AC Bode plots (Magnitude dB + dashed Phase deg + `-3 dB` crosshair callout).
- Expanded deterministic self-test suite to `36/36`.

## 1.1.0 - 2026-12-28

- 4-layer PCB stackup (`layers=4`): `In1.Cu` GND plane and `In2.Cu` power plane copper pours (`G36*` RS-274X Gerber pours `In1_Cu.gbr` / `In2_Cu.gbr`), KiCad 8 `(zone ...)` thermal relief spokes, and automatic plane-stitching vias (`Closes #1`).
- SPICE `.subckt` / `X` macro expansion in `kirca import`, built-in `.kirc` macros (`rc_pi_filter`, `esd_clamp`), and Touchstone v1.1 `.s2p` 2-port S-parameter export (`--s2p OUT.s2p`, MCP `touchstone_s2p`, and WASM Studio `.s2p` button) (`Closes #2`).
- Added 7th reference template `rf-4layer-pi-filter` and expanded self-tests to `32/32`.

## 1.0.0 - 2026-12-27

Initial public release of `kirca`.

- Declarative `.kirc` hardware specification language and standard SPICE `.cir` importer.
- Clean-room Modified Nodal Analysis (MNA) SPICE solver supporting `.op` DC Newton-Raphson (resistors, capacitors, inductors, voltage/current sources, Shockley diodes/LEDs, LDO regulators, op-amps, NMOS switches), `.tran` Backward-Euler transient with RMS Joule current, and `.ac` Complex64 Bode sweep with `-3 dB` cutoff calculation.
- 2-layer (`F.Cu`/`B.Cu`) `0.25 mm` grid A* PCB auto-router with Prim MST net ordering, clearance halos, via insertion, and collinear segment merging.
- Manufacturing and SPICE-coupled thermal DRC: board outline keepout, component courtyard overlap, unrouted checks, IPC-2221 external 1 oz copper trace RMS ampacity, SMD package power derating, and inline `assert` hardware contracts (exit code `3` on failure).
- Built-in zero-GPU 4-panel studio PNG renderer (`1200x820`: top photorealistic PCB, 2.5D isometric board with live SPICE LED emission, Tektronix-style oscilloscope/Bode plot, and copper/thermal X-Ray scorecard).
- Fabrication exporters: KiCad 8 `.kicad_pcb`, clean-room PKZIP RS-274X Gerber + Excellon drill + `bom.csv` + `cpl.csv`, dimensioned fabrication blueprint SVG, and SPICE `.cir`.
- 4-tool stdio JSON-RPC 2.0 MCP server (`kirca_eval`, `kirca_inspect`, `kirca_templates`, `kirca_import_spice`).
- Zero-crate `282 KB` WebAssembly build (`docs/kirca.wasm`) powering the live browser Studio on GitHub Pages.
- 28 deterministic built-in self-tests (`kirca selftest`).
