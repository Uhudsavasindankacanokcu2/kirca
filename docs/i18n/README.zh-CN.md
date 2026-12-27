# kirca

[English](../../README.md) · **中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Türkçe](README.tr.md) · [在线 WebAssembly Studio](https://uhudsavasindankacanokcu2.github.io/kirca/)

**单文件 619 KB 纯 Rust 无头 SPICE 电路仿真器、双层 PCB 自动布线器、IPC-2221 热 DRC 与 Gerber/KiCad 8 引擎（零依赖、零 GPU）。**

## 核心能力

- **声明式 `.kirc` 硬件规格与 SPICE `.cir` 导入**：单文件描述电路原理、器件封装、仿真指令与内联 `assert` 硬件契约。
- **纯净 MNA SPICE 求解器**：支持 `.op` 非线性直流牛顿迭代（二极管/LED、LDO、运放、NMOS）、`.tran` 后向欧拉瞬态波形与 RMS 电流计算，以及 `.ac` 复数波特图与 `-3 dB` 截止频率求解。
- **双层 (`F.Cu`/`B.Cu`) A* 自动布线**：`0.25 mm` 网格、安全间距光环、自动打过孔与共线线段合并。
- **SPICE 耦合 IPC-2221 铜箔载流与贴片封装热降额 DRC**：在流片前拦截走线过流与电阻/LED 过热（失败时返回退出码 `3`）。
- **零 GPU 1200x820 四视图渲染与一键制造输出**：同步生成顶层仿真 PCB、2.5D 等轴测板图、示波器/波特图、铜箔热 X-Ray，以及 KiCad 8 `.kicad_pcb`、尺寸蓝图 SVG 和 RS-274X Gerber + Excellon + BOM + CPL ZIP 包。
- **282 KB WebAssembly 浏览器工作台 & 4 工具 MCP 服务器**：零后端运行，支持 Claude Code、Codex、Cursor 与 Antigravity。

## 快速安装

```bash
# Claude Code Marketplace
claude plugin install kirca --marketplace Uhudsavasindankacanokcu2/kirca

# Homebrew
brew install Uhudsavasindankacanokcu2/tap/kirca

# 验证全部 28 项物理、布线与制造自检
kirca selftest
kirca eval usb-ldo-3v3 --strict --render studio.png --fab fab-gerbers.zip --kicad board.kicad_pcb
```
