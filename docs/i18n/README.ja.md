# kirca

[English](../../README.md) · [中文](README.zh-CN.md) · **日本語** · [한국어](README.ko.md) · [Türkçe](README.tr.md) · [ライブ WebAssembly Studio](https://uhudsavasindankacanokcu2.github.io/kirca/)

**依存クレート 0・GPU 不要・単一 619 KB Rust バイナリで動作するヘッドレス SPICE 回路シミュレータ、2 層 PCB 自動配線、IPC-2221 熱 DRC、Gerber/KiCad 8 出力エンジン。**

## 主な機能

- **宣言型 `.kirc` DSL と SPICE `.cir` インポート**：回路接続、フットプリント、シミュレーション設定、インライン `assert` 契約を 1 ファイルで記述。
- **独自実装 MNA SPICE ソルバ**：`.op` 非線形 DC（Shockley ダイオード/LED、LDO、オペアンプ、NMOS）、`.tran` 過渡解析と実効電流、`.ac` 複素ボード線図および `-3 dB` カットオフ周波数を計算。
- **2 層 (`F.Cu`/`B.Cu`) A* 自動ルータ**：`0.25 mm` グリッド、クリアランス確保、自動ビア挿入に対応。
- **SPICE 連携 IPC-2221 配線許容電流 & SMD 許容電力 DRC**：製造前に過電流パターンや 0603 抵抗の過熱を検出し、終了コード `3` で CI を停止。
- **GPU 不要の 1200x820 4 パネル PNG レンダリングと製造データ出力**：トップ PCB、2.5D アイソメトリック、オシロスコープ/ボード線図、熱 X-Ray に加え、KiCad 8 `.kicad_pcb`、SVG 図面、RS-274X Gerber + Excellon + BOM + CPL の ZIP を生成。
- **282 KB WebAssembly スタジオ & 4 ツール MCP サーバ**：ブラウザ完結で実行でき、Claude Code・Codex・Cursor・Antigravity に対応。

## インストール

```bash
# Claude Code Marketplace
claude plugin install kirca --marketplace Uhudsavasindankacanokcu2/kirca

# Homebrew
brew install Uhudsavasindankacanokcu2/tap/kirca

# 28 項目の決定論的セルフテストを実行
kirca selftest
kirca eval usb-ldo-3v3 --strict --render studio.png --fab fab-gerbers.zip --kicad board.kicad_pcb
```
