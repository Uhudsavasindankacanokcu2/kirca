# kirca

[English](../../README.md) · [中文](README.zh-CN.md) · [日本語](README.ja.md) · **한국어** · [Türkçe](README.tr.md) · [라이브 WebAssembly Studio](https://uhudsavasindankacanokcu2.github.io/kirca/)

**외부 크레이트 0개, GPU 불필요, 단일 619 KB Rust 바이너리로 동작하는 헤드리스 SPICE 회로 시뮬레이터, 2층 PCB 자동 라우터, IPC-2221 열 DRC 및 Gerber/KiCad 8 엔진.**

## 핵심 기능

- **선언형 `.kirc` 스펙 및 SPICE `.cir` 가져오기**: 회로 연결, SMD 패키지, 시뮬레이션 설정, 인라인 `assert` 하드웨어 계약을 한 파일로 관리합니다.
- **자체 MNA SPICE 솔버**: `.op` 비선형 DC(다이오드/LED, LDO, OP-AMP, NMOS), `.tran` 과도 파형 및 RMS 전류, `.ac` 보드 플롯과 `-3 dB` 차단 주파수를 계산합니다.
- **2층(`F.Cu`/`B.Cu`) A* PCB 자동 라우터**: `0.25 mm` 그리드, 클리어런스 검사, 자동 비아 삽입을 지원합니다.
- **SPICE 연동 IPC-2221 배선 전류 및 SMD 패키지 열 DRC**: 제작 전 과전류 트레이스와 소자 과열을 탐지해 종료 코드 `3`으로 차단합니다.
- **GPU 없는 1200x820 4패널 스튜디오 PNG 및 제조 산출물**: 탑뷰 PCB, 2.5D 아이소메트릭, 오실로스코프/보드 플롯, 열 X-Ray와 함께 KiCad 8 `.kicad_pcb`, SVG 청사진, RS-274X Gerber + Excellon + BOM + CPL ZIP을 출력합니다.
- **282 KB WebAssembly 스튜디오 및 4도구 MCP 서버**: 서버 없이 브라우저에서 즉시 실행되며 Claude Code, Codex, Cursor, Antigravity와 연동됩니다.

## 설치

```bash
# Claude Code Marketplace
claude plugin install kirca --marketplace Uhudsavasindankacanokcu2/kirca

# Homebrew
brew install Uhudsavasindankacanokcu2/tap/kirca

# 28개 결정론적 자가 검증 실행
kirca selftest
kirca eval usb-ldo-3v3 --strict --render studio.png --fab fab-gerbers.zip --kicad board.kicad_pcb
```
