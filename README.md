<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg" />
    <img src="assets/logo.svg" alt="kirca logo" width="320" />
  </picture>
</p>

<p align="center">
  <strong>Headless SPICE circuit simulator, 45-degree mitered 2L/4L PCB auto-router, IPC-2221/IPC-2141 DRC, and KiCad 8/Gerber engine in a single 668 KB Rust binary (zero crates, zero GPU).</strong>
</p>

<p align="center">
  <a href="https://uhudsavasindankacanokcu2.github.io/kirca/"><strong>Try Live WebAssembly Studio</strong></a> ·
  <a href="docs/i18n/README.zh-CN.md">中文</a> ·
  <a href="docs/i18n/README.ja.md">日本語</a> ·
  <a href="docs/i18n/README.ko.md">한국어</a> ·
  <a href="docs/i18n/README.tr.md">Türkçe</a>
</p>

<p align="center">
  <a href="https://github.com/Uhudsavasindankacanokcu2/kirca/actions/workflows/ci.yml"><img src="https://github.com/Uhudsavasindankacanokcu2/kirca/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/Uhudsavasindankacanokcu2/kirca/releases"><img src="https://img.shields.io/github/v/release/Uhudsavasindankacanokcu2/kirca?color=22c55e" alt="Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/crates-0-brightgreen.svg" alt="Zero Dependencies" />
</p>

<p align="center">
  <img src="assets/hero-studio.png" alt="kirca 4-panel studio output for usb-ldo-3v3: top PCB, 2.5D isometric board with live LED emission, SPICE oscilloscope, and IPC-2221 copper X-Ray" width="100%" />
</p>

## Why kirca exists

Designing and verifying a small PCB normally forces you (or an AI coding agent) to stitch together ~2.0 GB of GUI tools: KiCad, ngspice, FreeRouting, a Python script for BOM/CPL, and a headless display server just to preview the board. None of them share a single source of truth, and none of them stop a build when a 0603 resistor silently dissipates 260 mW or a 0.15 mm trace carries 2.5 A.

`kirca` collapses that whole loop into one self-contained Rust binary (`668 KB` native, `292 KB` WebAssembly, `0` external crates):

1. Write a declarative `.kirc` board spec (or import an existing SPICE `.cir` netlist with `.subckt` macro expansion).
2. `kirca` solves non-linear SPICE `.op` DC Newton-Raphson (including Zener diodes and Ebers-Moll NPN BJTs), `.tran` Backward-Euler transient waveforms, and `.ac` Complex64 Bode sweeps (magnitude + phase + `-3 dB` cutoff).
3. It routes `F.Cu` and `B.Cu` (plus `In1.Cu`/`In2.Cu` 4-layer copper planes) on a `0.25 mm` A* grid with automatic via insertion and 45-degree mitered trace chamfering.
4. It runs SPICE-coupled IPC-2221 copper trace RMS ampacity checks, IPC-2141 microstrip impedance `Z0` (`z0_ohm()`), SMD package thermal derating checks, courtyard/keepout DRC, and inline `assert` hardware contracts (exiting with code `3` on failure).
5. It renders a `1200x820` 4-panel studio PNG without a GPU, and writes KiCad 8 `.kicad_pcb` + `.kicad_sch`, Touchstone `.s2p`, dimensioned SVG blueprints, SPICE `.cir`, and a fab-ready PKZIP archive containing RS-274X Gerbers, Excellon drill, `bom.csv`, and `cpl.csv`.

| Metric | KiCad + ngspice + FreeRouting | `kirca` |
| :--- | :--- | :--- |
| Install footprint | ~2.0 GB + X11/OpenGL/JVM | **668 KB** native / **292 KB** WASM |
| External dependencies | Qt, OpenGL, Java, ngspice, Python | **0** crates (Rust stdlib only) |
| SPICE + 2L route + thermal DRC | Seconds across 3 tools | **0.98 ms** (`usb-ldo-3v3`, Apple M2) |
| Full pipeline + 1200x820 studio PNG + Gerber ZIP | Manual export / headless xvfb | **32.48 ms** end-to-end |
| SPICE-coupled IPC-2221 + IPC-2141 Z0 + SMD DRC | Manual spreadsheets | Built-in, blocks CI via exit `3` |
| Browser playground | Not available | [Live WASM Studio](https://uhudsavasindankacanokcu2.github.io/kirca/) (runs 100% client-side) |

## Live WebAssembly Studio

Open **[uhudsavasindankacanokcu2.github.io/kirca](https://uhudsavasindankacanokcu2.github.io/kirca/)** to edit `.kirc` specs or paste SPICE `.cir` netlists directly in your browser. Everything runs locally inside `docs/kirca.wasm` (`292 KB`) with zero backend calls, including real-time PNG/SVG rendering and 1-click `.kicad_sch` + `.kicad_pcb` + `.s2p` + Gerber ZIP downloads.

## Catching a hardware bug before fab

Here is the built-in `led-overcurrent-bug` board: a 5V rail driving a red LED through a 68 ohm `0603` resistor.

```kirc
board "led_overcurrent" size=(34mm, 22mm) layers=2 mask=crimson trace=0.25mm {
  v1 = vsource("V1", pos=VCC, neg=GND, dc=5.0)
  j1 = connector("J1", HDR2, pins=[VCC, GND], at=(6mm, 11mm))
  r1 = resistor("R1", 0603, val=68, at=(16mm, 11mm), a=VCC, b=n_led)
  d1 = led("D1", 0603, color=red, vf=1.9, at=(26mm, 11mm), a=n_led, k=GND)

  assert current("D1") <= 20mA, "LED current within 20mA rating"
  assert power("R1") <= 100mW, "0603 resistor stays within 100mW rating"
  assert drc_errors() == 0, "Zero thermal or manufacturing DRC errors"
}
```

Running `kirca eval led-overcurrent-bug --strict` fails immediately (exit code `3`) because SPICE computes `I_D1 = 44.8 mA` and `P_R1 = 136.5 mW > 100 mW` for the `0603` package (`DRC-THERMAL-PACKAGE`). Changing `val=68` to `val=220` drops `R1` dissipation to `42 mW` and `D1` current to `13.9 mA`, turning every contract green.

## More engine renders (0 GPU, 100% pure Rust)

<table>
  <tr>
    <td width="50%">
      <img src="assets/bode-filter.png" alt="RC 1.59 kHz lowpass filter AC Bode sweep and PCB render" />
      <br />
      <sub><code>kirca eval rc-lowpass-1khz --render assets/bode-filter.png</code> (<code>f_-3dB = 1592.3 Hz</code>, 0.59 ms solve+route)</sub>
    </td>
    <td width="50%">
      <img src="assets/buck-pwm.png" alt="20 kHz buck LC filter transient ripple and matte black PCB render" />
      <br />
      <sub><code>kirca eval buck-lc-filter --render assets/buck-pwm.png</code> (<code>VOUT = 2.498 V</code>, <code>46.6 mV</code> ripple, 2.87 ms)</sub>
    </td>
  </tr>
</table>

## Install

### Claude Code Marketplace

```bash
claude plugin install kirca --marketplace Uhudsavasindankacanokcu2/kirca
```

### Homebrew (macOS / Linux)

```bash
brew install Uhudsavasindankacanokcu2/tap/kirca
```

### Shell installer (SHA-256 verified)

```bash
curl -fsSL https://raw.githubusercontent.com/Uhudsavasindankacanokcu2/kirca/main/install.sh | sh
```

### Build from source (0 crates)

```bash
git clone https://github.com/Uhudsavasindankacanokcu2/kirca.git
cd kirca
cargo build --release
./target/release/kirca selftest
```

## CLI reference

```bash
# Simulate, route, check contracts, render studio PNG + blueprint SVG, export KiCad 8 + Gerber ZIP + Touchstone .s2p
kirca eval rf-4layer-pi-filter --strict \
  --render studio.png \
  --draw blueprint.svg \
  --kicad board.kicad_pcb \
  --fab fab-gerbers.zip \
  --s2p filter.s2p \
  --netlist circuit.cir

# Render a single panel view (quad, top, iso, scope, xray)
kirca eval buck-lc-filter --view iso --render board-iso.png

# Machine-readable JSON output for agents and CI scripts
kirca eval rc-lowpass-1khz --json

# Import a standard SPICE .cir netlist into an auto-placed .kirc board
kirca import filter.cir -o filter.kirc

# List or verify all 7 built-in reference boards
kirca templates --verify-all

# Run the 32 deterministic physics, routing, 4-layer plane, subckt, Touchstone, and export self-tests
kirca selftest

# Benchmark the full end-to-end pipeline locally
kirca bench
```

## MCP Server (4 compact tools)

`kirca mcp` exposes a zero-dependency stdio JSON-RPC 2.0 server for Claude Code, Codex, Cursor, Gemini CLI, and Antigravity:

- `kirca_eval` - run SPICE + 2L router + thermal DRC + contracts, optionally emitting PNG, SVG, KiCad 8, or Gerber ZIP
- `kirca_inspect` - return structured JSON node voltages, transient ripple, AC `-3 dB` cutoff, component power, and DRC results
- `kirca_templates` - list or fetch the 6 built-in reference `.kirc` boards
- `kirca_import_spice` - convert a standard SPICE `.cir` netlist into a routable `.kirc` board

```json
{
  "mcpServers": {
    "kirca": {
      "command": "kirca",
      "args": ["mcp"]
    }
  }
}
```

## GitHub Action

Gate hardware pull requests in CI without installing KiCad or ngspice:

```yaml
- uses: Uhudsavasindankacanokcu2/kirca@v1.0.0
  with:
    spec: boards/power-rail.kirc
    render: artifacts/power-rail.png
    fab: artifacts/power-rail-gerbers.zip
    kicad: artifacts/power-rail.kicad_pcb
```

## Verification & self-test suite

`kirca selftest` executes 32 deterministic checks covering engineering-unit parsing, exact DC resistor divider and Wheatstone bridge equations, Shockley diode/LED forward curves, LDO regulation, 2x op-amp gain, NMOS triode/cutoff switching, RC `63.2%` tau transient response, 20 kHz buck LC ripple filtering, AC `-3 dB` cutoff and `-45 deg` phase shift, SPICE `.cir` + `.subckt` macro expansion, auto-placement, 2-layer and 4-layer (`In1.Cu`/`In2.Cu`) A* routing with stitching vias, courtyard/outline DRC, SPICE-coupled IPC-2221 ampacity and 0603 thermal derating, inline `assert` contracts, PNG/SVG/KiCad 8/PKZIP Gerber/Touchstone `.s2p` outputs, and MCP JSON-RPC roundtrips.

## License

MIT. See [LICENSE](LICENSE).
