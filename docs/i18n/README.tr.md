# kirca

[English](../../README.md) · [中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Türkçe** · [Canlı WebAssembly Studio](https://uhudsavasindankacanokcu2.github.io/kirca/)

**Tek 619 KB saf Rust ikilisi içinde harici bağımlılıksız ve GPU gerektirmeyen SPICE devre simülatörü, 2 katmanlı PCB otomatik yönlendirici, IPC-2221 termal DRC ve Gerber/KiCad 8 üretim motoru.**

## Neler yapar?

- **Bildirimsel `.kirc` dili ve SPICE `.cir` içe aktarma**: Devre topolojisini, SMD kılıflarını, simülasyonları ve satır içi `assert` donanım sözleşmelerini tek dosyada tanımlar.
- **Temiz odada yazılmış MNA SPICE çözücü**: `.op` doğrusal olmayan DC (diyot/LED, LDO, op-amp, NMOS), `.tran` geçici rejim + RMS akım ve `.ac` Bode taraması (`-3 dB` kesim frekansı) hesaplar.
- **2 katmanlı (`F.Cu`/`B.Cu`) A* PCB yönlendirici**: `0.25 mm` ızgara, güvenlik boşluğu ve otomatik via yerleşimi ile %100 yönlendirme sağlar.
- **SPICE bağlantılı IPC-2221 bakır yol akım ve SMD güç DRC denetimi**: Üretime gitmeden önce aşırı akım taşıyan yolları ve aşırı ısınan direnç/LED kılıflarını çıkış kodu `3` ile durdurur.
- **GPU gerektirmeyen 1200x820 4 panelli stüdyo PNG ve üretim dosyaları**: Üst PCB, 2.5D izometrik kart, osiloskop/Bode grafiği ve termal X-Ray çıktılarının yanında KiCad 8 `.kicad_pcb`, SVG teknik çizim ve RS-274X Gerber + Excellon + BOM + CPL ZIP arşivi üretir.
- **282 KB WebAssembly Studio ve 4 araçlı MCP sunucusu**: Sunucu olmadan tarayıcıda çalışır; Claude Code, Codex, Cursor ve Antigravity ile doğrudan entegre olur.

## Kurulum

```bash
# Claude Code Marketplace
claude plugin install kirca --marketplace Uhudsavasindankacanokcu2/kirca

# Homebrew
brew install Uhudsavasindankacanokcu2/tap/kirca

# 28 deterministik fizik, yönlendirme ve üretim testini çalıştır
kirca selftest
kirca eval usb-ldo-3v3 --strict --render studio.png --fab fab-gerbers.zip --kicad board.kicad_pcb
```
