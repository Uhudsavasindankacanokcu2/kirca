//! Zero-dependency pure-Rust studio PNG renderer for `kirca`.
//! Renders photorealistic top-down PCB, 2.5D isometric board, Tektronix-style SPICE
//! oscilloscope/Bode plots, and copper/IPC-2221 thermal X-Ray panels with zero GPU.

use crate::drc::ipc2141_microstrip_z0_ohm;
use crate::dsl::{format_eng, CompKind, Package, SolderMask};
use crate::export::crc32;
use crate::EvalBundle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderView {
    Quad,
    Top,
    Iso,
    Scope,
    Xray,
}

impl RenderView {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" | "pcb" => Self::Top,
            "iso" | "3d" => Self::Iso,
            "scope" | "spice" | "bode" => Self::Scope,
            "xray" | "thermal" | "copper" => Self::Xray,
            _ => Self::Quad,
        }
    }
}

struct Canvas {
    w: usize,
    h: usize,
    buf: Vec<u8>, // RGB24
}

impl Canvas {
    fn new(w: usize, h: usize, bg: (u8, u8, u8)) -> Self {
        let mut buf = vec![0u8; w * h * 3];
        for px in 0..(w * h) {
            buf[px * 3] = bg.0;
            buf[px * 3 + 1] = bg.1;
            buf[px * 3 + 2] = bg.2;
        }
        Self { w, h, buf }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, col: (u8, u8, u8), alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.001 {
            return;
        }
        let a = alpha.min(1.0);
        let idx = (y as usize * self.w + x as usize) * 3;
        let inv = 1.0 - a;
        self.buf[idx] = (self.buf[idx] as f32 * inv + col.0 as f32 * a).clamp(0.0, 255.0) as u8;
        self.buf[idx + 1] =
            (self.buf[idx + 1] as f32 * inv + col.1 as f32 * a).clamp(0.0, 255.0) as u8;
        self.buf[idx + 2] =
            (self.buf[idx + 2] as f32 * inv + col.2 as f32 * a).clamp(0.0, 255.0) as u8;
    }

    #[inline]
    fn add_glow_px(&mut self, x: i32, y: i32, col: (u8, u8, u8), strength: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || strength <= 0.001 {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 3;
        self.buf[idx] = (self.buf[idx] as f32 + col.0 as f32 * strength).clamp(0.0, 255.0) as u8;
        self.buf[idx + 1] =
            (self.buf[idx + 1] as f32 + col.1 as f32 * strength).clamp(0.0, 255.0) as u8;
        self.buf[idx + 2] =
            (self.buf[idx + 2] as f32 + col.2 as f32 * strength).clamp(0.0, 255.0) as u8;
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: (u8, u8, u8), alpha: f32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, col, alpha);
            }
        }
    }

    fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: (u8, u8, u8), alpha: f32) {
        self.fill_rect(x, y, w, 1, col, alpha);
        self.fill_rect(x, y + h - 1, w, 1, col, alpha);
        self.fill_rect(x, y, 1, h, col, alpha);
        self.fill_rect(x + w - 1, y, 1, h, col, alpha);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        col: (u8, u8, u8),
        alpha: f32,
    ) {
        let r = r.min(w * 0.5).min(h * 0.5);
        let x0 = (x - 1.0).floor() as i32;
        let y0 = (y - 1.0).floor() as i32;
        let x1 = (x + w + 1.0).ceil() as i32;
        let y1 = (y + h + 1.0).ceil() as i32;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5 - r;
        let hh = h * 0.5 - r;

        for py in y0..=y1 {
            for px in x0..=x1 {
                let dx = (px as f32 + 0.5 - cx).abs() - hw;
                let dy = (py as f32 + 0.5 - cy).abs() - hh;
                let dist = (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - r;
                if dist <= 0.75 {
                    let cov = (0.75 - dist).clamp(0.0, 1.0);
                    self.blend_px(px, py, col, cov * alpha);
                }
            }
        }
    }

    fn draw_aa_circle(&mut self, cx: f32, cy: f32, r: f32, col: (u8, u8, u8), alpha: f32) {
        let x0 = (cx - r - 1.5).floor() as i32;
        let y0 = (cy - r - 1.5).floor() as i32;
        let x1 = (cx + r + 1.5).ceil() as i32;
        let y1 = (cy + r + 1.5).ceil() as i32;
        for py in y0..=y1 {
            for px in x0..=x1 {
                let d = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) - r;
                if d <= 0.8 {
                    let cov = (0.8 - d).clamp(0.0, 1.0);
                    self.blend_px(px, py, col, cov * alpha);
                }
            }
        }
    }

    fn draw_glow(&mut self, cx: f32, cy: f32, radius: f32, col: (u8, u8, u8), intensity: f32) {
        let x0 = (cx - radius).floor() as i32;
        let y0 = (cy - radius).floor() as i32;
        let x1 = (cx + radius).ceil() as i32;
        let y1 = (cy + radius).ceil() as i32;
        for py in y0..=y1 {
            for px in x0..=x1 {
                let d = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) / radius.max(1.0);
                if d < 1.0 {
                    let falloff = (1.0 - d) * (1.0 - d);
                    self.add_glow_px(px, py, col, falloff * intensity);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_aa_segment(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        radius: f32,
        col: (u8, u8, u8),
        alpha: f32,
        glow: bool,
    ) {
        let pad = radius + if glow { 3.5 } else { 1.5 };
        let min_x = (x1.min(x2) - pad).floor() as i32;
        let max_x = (x1.max(x2) + pad).ceil() as i32;
        let min_y = (y1.min(y2) - pad).floor() as i32;
        let max_y = (y1.max(y2) + pad).ceil() as i32;
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len2 = dx * dx + dy * dy;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let t = if len2 < 1e-6 {
                    0.0
                } else {
                    (((fx - x1) * dx + (fy - y1) * dy) / len2).clamp(0.0, 1.0)
                };
                let proj_x = x1 + t * dx;
                let proj_y = y1 + t * dy;
                let d = (fx - proj_x).hypot(fy - proj_y);
                if d <= radius + 0.9 {
                    let cov = (radius + 0.9 - d).clamp(0.0, 1.0);
                    self.blend_px(px, py, col, cov * alpha);
                } else if glow && d <= radius + 3.4 {
                    let g = (1.0 - (d - radius) / 3.4).powi(2) * 0.35 * alpha;
                    self.add_glow_px(px, py, col, g);
                }
            }
        }
    }

    fn fill_quad(&mut self, pts: [(f32, f32); 4], col: (u8, u8, u8), alpha: f32) {
        self.fill_tri(pts[0], pts[1], pts[2], col, alpha);
        self.fill_tri(pts[0], pts[2], pts[3], col, alpha);
    }

    fn fill_tri(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        col: (u8, u8, u8),
        alpha: f32,
    ) {
        let min_x = p0.0.min(p1.0).min(p2.0).floor() as i32;
        let max_x = p0.0.max(p1.0).max(p2.0).ceil() as i32;
        let min_y = p0.1.min(p1.1).min(p2.1).floor() as i32;
        let max_y = p0.1.max(p1.1).max(p2.1).ceil() as i32;

        let edge = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| -> f32 {
            (c.0 - a.0) * (b.1 - a.1) - (c.1 - a.1) * (b.0 - a.0)
        };
        let area = edge(p0, p1, p2);
        if area.abs() < 1e-4 {
            return;
        }
        let sign = if area > 0.0 { 1.0 } else { -1.0 };

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let p = (px as f32 + 0.5, py as f32 + 0.5);
                let w0 = edge(p1, p2, p) * sign;
                let w1 = edge(p2, p0, p) * sign;
                let w2 = edge(p0, p1, p) * sign;
                if w0 >= -0.25 && w1 >= -0.25 && w2 >= -0.25 {
                    self.blend_px(px, py, col, alpha);
                }
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, col: (u8, u8, u8), scale: i32) {
        let mut cx = x;
        let sc = scale.max(1);
        for ch in text.chars() {
            let glyph = glyph_5x8(ch);
            for (row, &bits) in glyph.iter().enumerate() {
                for col_i in 0..5 {
                    if ((bits >> (4 - col_i)) & 1) != 0 {
                        let px = cx + col_i * sc;
                        let py = y + (row as i32) * sc;
                        if sc == 1 {
                            self.blend_px(px, py, col, 0.98);
                            // Subtle horizontal sub-pixel smoothing on diagonal strokes
                            let left = col_i > 0 && ((bits >> (5 - col_i)) & 1) != 0;
                            let right = col_i < 4 && ((bits >> (3 - col_i)) & 1) != 0;
                            if !left && row > 0 && ((glyph[row - 1] >> (4 - col_i)) & 1) == 0 {
                                self.blend_px(px - 1, py, col, 0.16);
                            }
                            if !right && row + 1 < 8 && ((glyph[row + 1] >> (4 - col_i)) & 1) == 0 {
                                self.blend_px(px + 1, py, col, 0.16);
                            }
                        } else {
                            self.fill_rect(px, py, sc, sc, col, 0.98);
                        }
                    }
                }
            }
            cx += 6 * sc;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_dashed_segment(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        radius: f32,
        col: (u8, u8, u8),
        alpha: f32,
        dash: f32,
        gap: f32,
    ) {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let total = dx.hypot(dy);
        if total < 0.5 {
            return;
        }
        let ux = dx / total;
        let uy = dy / total;
        let mut d = 0.0f32;
        while d < total {
            let d_end = (d + dash).min(total);
            self.draw_aa_segment(
                x1 + ux * d,
                y1 + uy * d,
                x1 + ux * d_end,
                y1 + uy * d_end,
                radius,
                col,
                alpha,
                false,
            );
            d += dash + gap;
        }
    }

    fn encode_png(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 3 + 1024);
        // PNG signature
        out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

        // IHDR
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&(self.w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(self.h as u32).to_be_bytes());
        ihdr.push(8); // bit depth
        ihdr.push(2); // color type: Truecolor RGB
        ihdr.push(0); // compression
        ihdr.push(0); // filter
        ihdr.push(0); // interlace
        write_png_chunk(&mut out, b"IHDR", &ihdr);

        // Build filtered scanlines (filter byte 0 = None per row).
        let row_stride = self.w * 3;
        let mut raw = Vec::with_capacity(self.h * (row_stride + 1));
        for y in 0..self.h {
            raw.push(0u8);
            raw.extend_from_slice(&self.buf[y * row_stride..(y + 1) * row_stride]);
        }

        // Wrap raw scanlines in valid zlib stored-DEFLATE stream (0 external deps!).
        let zlib = zlib_store(&raw);
        write_png_chunk(&mut out, b"IDAT", &zlib);
        write_png_chunk(&mut out, b"IEND", &[]);
        out
    }
}

fn write_png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn zlib_store(data: &[u8]) -> Vec<u8> {
    let max_blk = 65_535usize;
    let blocks = data.len().div_ceil(max_blk).max(1);
    let mut out = Vec::with_capacity(data.len() + blocks * 5 + 6);
    out.push(0x78); // CMF: deflate, 32K window
    out.push(0x01); // FLG: no dict, check bits valid (0x7801 % 31 == 0)

    let mut pos = 0usize;
    while pos < data.len() || (data.is_empty() && pos == 0) {
        let end = (pos + max_blk).min(data.len());
        let is_last = end >= data.len();
        let len = (end - pos) as u16;
        let nlen = !len;
        out.push(if is_last { 0x01 } else { 0x00 });
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&nlen.to_le_bytes());
        out.extend_from_slice(&data[pos..end]);
        pos = end;
        if data.is_empty() {
            break;
        }
    }

    // Adler-32 checksum
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in data {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let adler = (s2 << 16) | s1;
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

type Rgb = (u8, u8, u8);

fn mask_palette(mask: SolderMask) -> (Rgb, Rgb, Rgb, Rgb) {
    // (board_base, fcu_under_mask, bcu_muted, fr4_edge)
    match mask {
        SolderMask::Emerald => ((12, 74, 46), (26, 134, 82), (8, 52, 34), (176, 152, 92)),
        SolderMask::MatteBlack => ((22, 26, 32), (58, 66, 78), (34, 40, 50), (168, 146, 94)),
        SolderMask::RoyalBlue => ((16, 48, 108), (44, 102, 196), (12, 36, 82), (176, 152, 92)),
        SolderMask::CherryRed => ((108, 20, 32), (186, 48, 62), (76, 16, 24), (176, 152, 92)),
    }
}

/// Render the full 4-panel studio engineering sheet or a focused single panel to PNG bytes.
pub fn render_studio_png(b: &EvalBundle, view: RenderView) -> Vec<u8> {
    match view {
        RenderView::Quad => {
            let mut c = Canvas::new(1200, 820, (11, 15, 20));
            // Top global header bar
            c.fill_rect(0, 0, 1200, 42, (16, 22, 30), 1.0);
            c.fill_rect(0, 41, 1200, 1, (34, 48, 66), 1.0);
            let z0 = ipc2141_microstrip_z0_ohm(b.spec.trace_width_mm, b.spec.layers);
            let title = format!(
                "kirca 2.0  |  {}  |  {:.0}x{:.0}mm {}L {}  |  Z0={:.0} ohm  |  {} segs {} vias",
                b.spec.name,
                b.spec.width_mm,
                b.spec.height_mm,
                b.spec.layers,
                b.spec.mask.as_str(),
                z0,
                b.routed.traces.len(),
                b.routed.vias.len()
            );
            c.draw_text(18, 16, &title, (232, 240, 248), 1);
            let (badge_txt, badge_bg) = if b.passed() {
                ("VERIFIED PASS", (26, 134, 68))
            } else {
                ("CONTRACT FAIL", (192, 46, 52))
            };
            c.fill_rounded_rect(1042.0, 9.0, 140.0, 24.0, 12.0, badge_bg, 1.0);
            c.draw_text(1073, 17, badge_txt, (255, 255, 255), 1);

            draw_panel_top_pcb(&mut c, b, 14, 54, 580, 372);
            draw_panel_iso_pcb(&mut c, b, 606, 54, 580, 372);
            draw_panel_scope(&mut c, b, 14, 436, 580, 370);
            draw_panel_xray_scorecard(&mut c, b, 606, 436, 580, 370);
            c.encode_png()
        }
        RenderView::Top => {
            let mut c = Canvas::new(820, 560, (11, 15, 20));
            draw_panel_top_pcb(&mut c, b, 12, 12, 796, 536);
            c.encode_png()
        }
        RenderView::Iso => {
            let mut c = Canvas::new(820, 560, (11, 15, 20));
            draw_panel_iso_pcb(&mut c, b, 12, 12, 796, 536);
            c.encode_png()
        }
        RenderView::Scope => {
            let mut c = Canvas::new(820, 560, (11, 15, 20));
            draw_panel_scope(&mut c, b, 12, 12, 796, 536);
            c.encode_png()
        }
        RenderView::Xray => {
            let mut c = Canvas::new(820, 560, (11, 15, 20));
            draw_panel_xray_scorecard(&mut c, b, 12, 12, 796, 536);
            c.encode_png()
        }
    }
}

fn draw_panel_frame(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str) {
    c.fill_rounded_rect(
        x as f32,
        y as f32,
        w as f32,
        h as f32,
        6.0,
        (16, 22, 30),
        1.0,
    );
    c.stroke_rect(x, y, w, h, (35, 48, 66), 1.0);
    c.fill_rect(x + 1, y + 1, w - 2, 24, (20, 28, 38), 1.0);
    c.draw_text(x + 12, y + 8, title, (138, 180, 226), 1);
}

fn draw_panel_top_pcb(c: &mut Canvas, b: &EvalBundle, x: i32, y: i32, w: i32, h: i32) {
    draw_panel_frame(
        c,
        x,
        y,
        w,
        h,
        "Top PCB  |  45-deg Mitered Copper + ENIG Pads + Metallic Leads",
    );
    let (base_col, fcu_col, bcu_col, edge_col) = mask_palette(b.spec.mask);

    let pad_x = 34.0f32;
    let pad_y = 40.0f32;
    let avail_w = (w as f32) - pad_x * 2.0;
    let avail_h = (h as f32) - pad_y - 28.0;
    let scale = (avail_w / b.spec.width_mm as f32).min(avail_h / b.spec.height_mm as f32);
    let bw = b.spec.width_mm as f32 * scale;
    let bh = b.spec.height_mm as f32 * scale;
    let ox = x as f32 + (w as f32 - bw) * 0.5;
    let oy = y as f32 + 28.0 + (h as f32 - 34.0 - bh) * 0.5;

    // Multi-pass soft board drop shadow + 45-deg beveled FR-4 rim + solder mask substrate
    c.fill_rounded_rect(ox + 9.0, oy + 10.0, bw, bh, 8.0, (2, 4, 7), 0.36);
    c.fill_rounded_rect(ox + 5.0, oy + 6.0, bw, bh, 7.0, (3, 5, 9), 0.62);
    c.fill_rounded_rect(ox - 1.8, oy - 1.8, bw + 3.6, bh + 3.6, 6.5, edge_col, 0.90);
    c.fill_rounded_rect(ox, oy, bw, bh, 5.5, base_col, 1.0);

    // Subtle FR-4 woven fiberglass cross-hatch texture
    let step = (scale * 1.8).max(7.0) as i32;
    let mut gx = ox as i32 + 4;
    while gx < (ox + bw) as i32 - 4 {
        c.fill_rect(gx, oy as i32 + 2, 1, bh as i32 - 4, (255, 255, 255), 0.025);
        gx += step;
    }
    let mut gy = oy as i32 + 4;
    while gy < (oy + bh) as i32 - 4 {
        c.fill_rect(ox as i32 + 2, gy, bw as i32 - 4, 1, (255, 255, 255), 0.02);
        gy += step;
    }

    // Mounting corner alignment fiducials
    for &(mx, my) in &[
        (ox + 2.2 * scale, oy + 2.2 * scale),
        (ox + bw - 2.2 * scale, oy + 2.2 * scale),
        (ox + 2.2 * scale, oy + bh - 2.2 * scale),
        (ox + bw - 2.2 * scale, oy + bh - 2.2 * scale),
    ] {
        c.draw_aa_circle(mx, my, (0.9 * scale).max(4.5), (218, 178, 72), 1.0);
        c.draw_aa_circle(mx, my, (0.48 * scale).max(2.3), (12, 16, 22), 1.0);
    }

    // B.Cu bottom traces (subtle dark copper under mask)
    for t in &b.routed.traces {
        if t.layer == 1 {
            c.draw_aa_segment(
                ox + t.x1 as f32 * scale,
                oy + t.y1 as f32 * scale,
                ox + t.x2 as f32 * scale,
                oy + t.y2 as f32 * scale,
                ((t.width_mm as f32 * scale) * 0.55).max(1.4),
                bcu_col,
                0.85,
                false,
            );
        }
    }
    // F.Cu top traces (brighter embossed copper relief under solder mask + subtle specular ridge)
    for t in &b.routed.traces {
        if t.layer == 0 {
            let x1 = ox + t.x1 as f32 * scale;
            let y1 = oy + t.y1 as f32 * scale;
            let x2 = ox + t.x2 as f32 * scale;
            let y2 = oy + t.y2 as f32 * scale;
            let rad = ((t.width_mm as f32 * scale) * 0.55).max(1.6);
            c.draw_aa_segment(x1, y1, x2, y2, rad, fcu_col, 0.98, false);
            c.draw_aa_segment(
                x1,
                y1 - 0.5,
                x2,
                y2 - 0.5,
                (rad * 0.42).max(0.6),
                (
                    fcu_col.0.saturating_add(36),
                    fcu_col.1.saturating_add(36),
                    fcu_col.2.saturating_add(36),
                ),
                0.42,
                false,
            );
        }
    }

    // Plated vias (copper annular ring + ENIG gold rim + centered dark drilled hole)
    for v in b.routed.vias.iter().chain(b.routed.stitching_vias.iter()) {
        let vx = ox + v.x_mm as f32 * scale;
        let vy = oy + v.y_mm as f32 * scale;
        c.draw_aa_circle(vx, vy, (0.38 * scale).max(2.9), (188, 146, 54), 0.95);
        c.draw_aa_circle(vx, vy, (0.31 * scale).max(2.3), (234, 198, 92), 1.0);
        c.draw_aa_circle(vx, vy, (0.16 * scale).max(1.2), (8, 11, 15), 1.0);
    }

    // Gold ENIG Pads
    for p in &b.routed.pads {
        let px = ox + p.x_mm as f32 * scale;
        let py = oy + p.y_mm as f32 * scale;
        let pw = (p.w_mm as f32 * scale).max(3.5);
        let ph = (p.h_mm as f32 * scale).max(3.5);
        if p.drill_mm > 0.0 {
            c.draw_aa_circle(px, py, pw.max(ph) * 0.52, (230, 190, 82), 1.0);
            c.draw_aa_circle(
                px,
                py,
                (p.drill_mm as f32 * scale * 0.45).max(1.6),
                (12, 16, 22),
                1.0,
            );
        } else {
            c.fill_rounded_rect(
                px - pw * 0.5,
                py - ph * 0.5,
                pw,
                ph,
                1.5,
                (232, 192, 84),
                1.0,
            );
            c.fill_rect(
                (px - pw * 0.45) as i32,
                (py - ph * 0.45) as i32,
                (pw * 0.9) as i32,
                1,
                (255, 232, 152),
                0.7,
            );
        }
    }

    // 3D-shaded physical SMD/THT component bodies + silkscreen labels + live SPICE LED emission
    for comp in &b.spec.components {
        if comp.package == Package::Virtual {
            continue;
        }
        let geom = comp.package.geometry();
        let (cw, ch) = if (comp.rot_deg.abs() % 180) == 90 {
            (geom.body_h as f32 * scale, geom.body_w as f32 * scale)
        } else {
            (geom.body_w as f32 * scale, geom.body_h as f32 * scale)
        };
        let cx = ox + comp.x_mm as f32 * scale;
        let cy = oy + comp.y_mm as f32 * scale;

        // Drop shadow
        c.fill_rounded_rect(
            cx - cw * 0.5 + 2.0,
            cy - ch * 0.5 + 2.5,
            cw,
            ch,
            2.0,
            (0, 0, 0),
            0.48,
        );

        match &comp.kind {
            CompKind::Resistor { .. } => {
                // Silver end-caps + dark ruthenium ceramic body
                c.fill_rounded_rect(
                    cx - cw * 0.5,
                    cy - ch * 0.5,
                    cw,
                    ch,
                    1.8,
                    (196, 204, 214),
                    1.0,
                );
                c.fill_rounded_rect(
                    cx - cw * 0.30,
                    cy - ch * 0.46,
                    cw * 0.60,
                    ch * 0.92,
                    1.0,
                    (28, 32, 38),
                    1.0,
                );
            }
            CompKind::Capacitor { .. } => {
                // Silver end-caps + warm MLCC tan ceramic body
                c.fill_rounded_rect(
                    cx - cw * 0.5,
                    cy - ch * 0.5,
                    cw,
                    ch,
                    1.8,
                    (198, 206, 216),
                    1.0,
                );
                c.fill_rounded_rect(
                    cx - cw * 0.30,
                    cy - ch * 0.46,
                    cw * 0.60,
                    ch * 0.92,
                    1.0,
                    (176, 132, 86),
                    1.0,
                );
            }
            CompKind::Inductor { .. } => {
                c.fill_rounded_rect(cx - cw * 0.5, cy - ch * 0.5, cw, ch, 2.2, (74, 80, 92), 1.0);
                c.fill_rounded_rect(
                    cx - cw * 0.36,
                    cy - ch * 0.36,
                    cw * 0.72,
                    ch * 0.72,
                    1.5,
                    (52, 58, 68),
                    1.0,
                );
            }
            CompKind::Led { color, .. } => {
                let rgb = color.rgb();
                let i_ma = b
                    .sim
                    .comp_metrics
                    .get(&comp.id)
                    .map(|m| m.i_peak * 1e3)
                    .unwrap_or(0.0);
                let glow_amt = ((i_ma / 12.0) as f32).clamp(0.0, 1.25);
                c.fill_rounded_rect(
                    cx - cw * 0.5,
                    cy - ch * 0.5,
                    cw,
                    ch,
                    1.8,
                    (220, 224, 230),
                    1.0,
                );
                c.fill_rounded_rect(
                    cx - cw * 0.28,
                    cy - ch * 0.42,
                    cw * 0.56,
                    ch * 0.84,
                    2.0,
                    rgb,
                    0.95,
                );
                if glow_amt > 0.05 {
                    c.draw_glow(cx, cy, (cw.max(ch) * 2.1).max(18.0), rgb, glow_amt * 0.65);
                    c.draw_aa_circle(cx, cy, (cw.min(ch) * 0.25).max(2.0), (255, 255, 255), 0.75);
                }
            }
            CompKind::Connector => {
                if comp.package == Package::UsbC {
                    // Brushed stainless steel USB-C receptacle
                    c.fill_rounded_rect(
                        cx - cw * 0.5,
                        cy - ch * 0.5,
                        cw,
                        ch,
                        2.5,
                        (176, 184, 194),
                        1.0,
                    );
                    c.fill_rounded_rect(
                        cx - cw * 0.44,
                        cy - ch * 0.44,
                        cw * 0.88,
                        ch * 0.88,
                        2.0,
                        (148, 158, 170),
                        1.0,
                    );
                    c.fill_rect(
                        (cx - cw * 0.44) as i32,
                        (cy - ch * 0.16) as i32,
                        (cw * 0.5) as i32,
                        (ch * 0.32) as i32,
                        (48, 54, 62),
                        0.8,
                    );
                } else {
                    c.fill_rounded_rect(
                        cx - cw * 0.5,
                        cy - ch * 0.5,
                        cw,
                        ch,
                        1.5,
                        (32, 36, 42),
                        0.92,
                    );
                }
            }
            CompKind::Zener { .. } | CompKind::Diode { .. } => {
                // Silver gull-wing end caps + black molded diode body + crisp silver cathode band
                c.fill_rounded_rect(
                    cx - cw * 0.5,
                    cy - ch * 0.5,
                    cw,
                    ch,
                    1.6,
                    (204, 212, 222),
                    1.0,
                );
                c.fill_rounded_rect(
                    cx - cw * 0.36,
                    cy - ch * 0.46,
                    cw * 0.72,
                    ch * 0.92,
                    1.2,
                    (24, 28, 34),
                    1.0,
                );
                // Cathode polarity bar on right side
                c.fill_rect(
                    (cx + cw * 0.16) as i32,
                    (cy - ch * 0.44) as i32,
                    (cw * 0.14).max(2.0) as i32,
                    (ch * 0.88).max(2.0) as i32,
                    (226, 232, 240),
                    0.95,
                );
            }
            _ => {
                // Draw metallic silver gull-wing leads connecting package body to each SMD pad
                let rad_rot = (comp.rot_deg as f32).to_radians();
                let (sr, cr) = rad_rot.sin_cos();
                for pad in &geom.pads {
                    let rx = pad.dx as f32 * cr - pad.dy as f32 * sr;
                    let ry = pad.dx as f32 * sr + pad.dy as f32 * cr;
                    let lx = cx + rx * scale;
                    let ly = cy + ry * scale;
                    c.draw_aa_segment(
                        cx,
                        cy,
                        lx,
                        ly,
                        (0.28 * scale).max(1.5),
                        (192, 202, 214),
                        0.96,
                        false,
                    );
                    c.draw_aa_circle(lx, ly, (0.24 * scale).max(1.4), (228, 236, 244), 0.85);
                }
                // Molded epoxy IC / LDO / BJT / MOSFET body
                c.fill_rounded_rect(cx - cw * 0.5, cy - ch * 0.5, cw, ch, 2.2, (28, 32, 40), 1.0);
                c.fill_rounded_rect(
                    cx - cw * 0.44,
                    cy - ch * 0.44,
                    cw * 0.88,
                    ch * 0.88,
                    1.6,
                    (40, 46, 56),
                    1.0,
                );
                // Pin-1 laser-etched orientation dot
                c.draw_aa_circle(cx - cw * 0.30, cy - ch * 0.30, 2.2, (212, 222, 234), 0.92);
            }
        }

        // Crisp white silkscreen designator above component
        let label_x = (cx - (comp.id.len() as f32 * 3.0)) as i32;
        let label_y = (cy - ch * 0.5 - 10.0) as i32;
        c.draw_text(label_x, label_y, &comp.id, (238, 244, 250), 1);
    }
}

fn draw_panel_iso_pcb(c: &mut Canvas, b: &EvalBundle, x: i32, y: i32, w: i32, h: i32) {
    draw_panel_frame(
        c,
        x,
        y,
        w,
        h,
        "2.5D Isometric View  |  Extruded FR-4 + Live LED Emission",
    );
    let (base_col, fcu_col, _, edge_col) = mask_palette(b.spec.mask);

    let bw = b.spec.width_mm as f32;
    let bh = b.spec.height_mm as f32;
    let span = (bw + bh) * 0.866;
    let scale = (((w as f32) * 0.78) / span).min(((h as f32) * 0.72) / ((bw + bh) * 0.5 + 8.0));
    let cx = x as f32 + w as f32 * 0.5;
    let cy = y as f32 + h as f32 * 0.56;

    let iso = |mx: f32, my: f32, mz: f32| -> (f32, f32) {
        let lx = mx - bw * 0.5;
        let ly = my - bh * 0.5;
        let sx = cx + (lx - ly) * 0.866 * scale;
        let sy = cy + (lx + ly) * 0.46 * scale - mz * scale;
        (sx, sy)
    };

    // Board drop shadow
    let sh = [
        iso(0.0, 0.0, -2.4),
        iso(bw, 0.0, -2.4),
        iso(bw, bh, -2.4),
        iso(0.0, bh, -2.4),
    ];
    c.fill_quad(sh, (3, 5, 8), 0.7);

    // FR-4 substrate thickness (1.6 mm extruded front edges)
    let thick = 1.6f32;
    let edge_left = [
        iso(0.0, bh, 0.0),
        iso(bw, bh, 0.0),
        iso(bw, bh, -thick),
        iso(0.0, bh, -thick),
    ];
    let edge_right = [
        iso(bw, 0.0, 0.0),
        iso(bw, bh, 0.0),
        iso(bw, bh, -thick),
        iso(bw, 0.0, -thick),
    ];
    let shade = |col: (u8, u8, u8), f: f32| -> (u8, u8, u8) {
        (
            (col.0 as f32 * f).clamp(0.0, 255.0) as u8,
            (col.1 as f32 * f).clamp(0.0, 255.0) as u8,
            (col.2 as f32 * f).clamp(0.0, 255.0) as u8,
        )
    };
    c.fill_quad(edge_left, shade(edge_col, 0.78), 1.0);
    c.fill_quad(edge_right, shade(edge_col, 0.58), 1.0);

    // Top solder mask face
    let top_quad = [
        iso(0.0, 0.0, 0.0),
        iso(bw, 0.0, 0.0),
        iso(bw, bh, 0.0),
        iso(0.0, bh, 0.0),
    ];
    c.fill_quad(top_quad, base_col, 1.0);

    // Traces projected onto top plane
    for t in &b.routed.traces {
        if t.layer == 0 {
            let p1 = iso(t.x1 as f32, t.y1 as f32, 0.03);
            let p2 = iso(t.x2 as f32, t.y2 as f32, 0.03);
            c.draw_aa_segment(p1.0, p1.1, p2.0, p2.1, 1.3, fcu_col, 0.92, false);
        }
    }

    // Gold pads projected onto top plane
    for p in &b.routed.pads {
        let hw = p.w_mm as f32 * 0.5;
        let hh = p.h_mm as f32 * 0.5;
        let q = [
            iso(p.x_mm as f32 - hw, p.y_mm as f32 - hh, 0.05),
            iso(p.x_mm as f32 + hw, p.y_mm as f32 - hh, 0.05),
            iso(p.x_mm as f32 + hw, p.y_mm as f32 + hh, 0.05),
            iso(p.x_mm as f32 - hw, p.y_mm as f32 + hh, 0.05),
        ];
        c.fill_quad(q, (228, 190, 82), 1.0);
    }

    // Sort physical components back-to-front by painter's depth (x + y)
    let mut order: Vec<usize> = b
        .spec
        .components
        .iter()
        .enumerate()
        .filter(|(_, c)| c.package != Package::Virtual)
        .map(|(i, _)| i)
        .collect();
    order.sort_by(|&a, &b_idx| {
        let da = b.spec.components[a].x_mm + b.spec.components[a].y_mm;
        let db = b.spec.components[b_idx].x_mm + b.spec.components[b_idx].y_mm;
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });

    for idx in order {
        let comp = &b.spec.components[idx];
        let geom = comp.package.geometry();
        let (cw, ch) = if (comp.rot_deg.abs() % 180) == 90 {
            (geom.body_h as f32, geom.body_w as f32)
        } else {
            (geom.body_w as f32, geom.body_h as f32)
        };
        let cz = geom.height_mm as f32;
        let x0 = comp.x_mm as f32 - cw * 0.48;
        let x1 = comp.x_mm as f32 + cw * 0.48;
        let y0 = comp.y_mm as f32 - ch * 0.48;
        let y1 = comp.y_mm as f32 + ch * 0.48;

        let top_col = match &comp.kind {
            CompKind::Capacitor { .. } => (182, 138, 92),
            CompKind::Resistor { .. } => (42, 48, 56),
            CompKind::Inductor { .. } => (84, 92, 106),
            CompKind::Led { color, .. } => color.rgb(),
            CompKind::Connector if comp.package == Package::UsbC => (176, 186, 198),
            _ => (46, 52, 64),
        };

        // Extruded 3D prism faces (top, south-left, east-right)
        let f_left = [
            iso(x0, y1, cz),
            iso(x1, y1, cz),
            iso(x1, y1, 0.05),
            iso(x0, y1, 0.05),
        ];
        let f_right = [
            iso(x1, y0, cz),
            iso(x1, y1, cz),
            iso(x1, y1, 0.05),
            iso(x1, y0, 0.05),
        ];
        let f_top = [
            iso(x0, y0, cz),
            iso(x1, y0, cz),
            iso(x1, y1, cz),
            iso(x0, y1, cz),
        ];
        c.fill_quad(f_left, shade(top_col, 0.72), 1.0);
        c.fill_quad(f_right, shade(top_col, 0.52), 1.0);
        c.fill_quad(f_top, top_col, 1.0);

        if let CompKind::Led { color, .. } = &comp.kind {
            let i_ma = b
                .sim
                .comp_metrics
                .get(&comp.id)
                .map(|m| m.i_peak * 1e3)
                .unwrap_or(0.0);
            if i_ma > 0.5 {
                let pt = iso(comp.x_mm as f32, comp.y_mm as f32, cz);
                c.draw_glow(
                    pt.0,
                    pt.1,
                    (scale * 4.5).max(20.0),
                    color.rgb(),
                    ((i_ma / 12.0) as f32).clamp(0.2, 1.1) * 0.7,
                );
            }
        }
    }
}

fn draw_panel_scope(c: &mut Canvas, b: &EvalBundle, x: i32, y: i32, w: i32, h: i32) {
    let has_ac = b.sim.ac.is_some();
    let title = if has_ac {
        "SPICE AC Bode Analyzer  |  Magnitude (dB), Phase (deg) & -3 dB Cutoff"
    } else {
        "SPICE Digital Oscilloscope  |  Transient & DC Operating Point"
    };
    draw_panel_frame(c, x, y, w, h, title);

    let gx = x + 48;
    let gy = y + 36;
    let gw = w - 66;
    let gh = h - 84;

    // Deep phosphor scope screen
    c.fill_rect(gx, gy, gw, gh, (6, 11, 16), 1.0);
    c.stroke_rect(gx, gy, gw, gh, (30, 48, 66), 1.0);

    // 10x8 graticule divisions
    for i in 1..10 {
        let lx = gx + (gw * i) / 10;
        c.fill_rect(lx, gy + 1, 1, gh - 2, (24, 38, 52), 0.75);
    }
    for j in 1..8 {
        let ly = gy + (gh * j) / 8;
        c.fill_rect(gx + 1, ly, gw - 2, 1, (24, 38, 52), 0.75);
    }

    let palette: [(u8, u8, u8); 4] = [
        (56, 218, 255), // cyan
        (255, 190, 62), // amber
        (255, 96, 168), // magenta
        (82, 238, 146), // green
    ];

    if let Some(ac) = &b.sim.ac {
        let mut plotted = Vec::new();
        let min_db = -40.0f64;
        let max_db = 10.0f64;
        let mut primary_fc: Option<(f64, String)> = None;

        for (idx, (net, mags)) in ac.mag_db.iter().enumerate() {
            if mags.len() < 2 {
                continue;
            }
            let col = palette[idx % palette.len()];
            plotted.push((net.clone(), col));
            if primary_fc.is_none() {
                if let Some(&fc) = ac.cutoff_hz.get(net) {
                    primary_fc = Some((fc, net.clone()));
                }
            }
            for i in 1..mags.len() {
                let x1 = gx as f32 + ((i - 1) as f32 / (mags.len() - 1) as f32) * gw as f32;
                let x2 = gx as f32 + (i as f32 / (mags.len() - 1) as f32) * gw as f32;
                let y1 = gy as f32
                    + (1.0
                        - ((mags[i - 1].clamp(min_db, max_db) - min_db) / (max_db - min_db))
                            as f32)
                        * gh as f32;
                let y2 = gy as f32
                    + (1.0 - ((mags[i].clamp(min_db, max_db) - min_db) / (max_db - min_db)) as f32)
                        * gh as f32;
                c.draw_aa_segment(x1, y1, x2, y2, 1.5, col, 1.0, true);
            }
            // Overlay dashed phase curve (0 deg at top -> -180 deg at bottom) for primary output net
            if let Some(phases) = ac.phase_deg.get(net) {
                if phases.len() == mags.len() && (net == "VOUT" || idx == 0) {
                    let ph_col = (255, 186, 68);
                    for i in 1..phases.len() {
                        let x1 =
                            gx as f32 + ((i - 1) as f32 / (phases.len() - 1) as f32) * gw as f32;
                        let x2 = gx as f32 + (i as f32 / (phases.len() - 1) as f32) * gw as f32;
                        let p1 = phases[i - 1].clamp(-180.0, 0.0);
                        let p2 = phases[i].clamp(-180.0, 0.0);
                        let y1 = gy as f32 + ((-p1 / 180.0) as f32) * gh as f32;
                        let y2 = gy as f32 + ((-p2 / 180.0) as f32) * gh as f32;
                        if i % 2 == 1 {
                            c.draw_aa_segment(x1, y1, x2, y2, 1.05, ph_col, 0.82, false);
                        }
                    }
                }
            }
        }

        // Draw vertical -3 dB cutoff crosshair & callout pill
        if let Some((fc, _)) = primary_fc {
            if let (Some(&f0), Some(&f1)) = (ac.freqs_hz.first(), ac.freqs_hz.last()) {
                if f0 > 0.0 && f1 > f0 && fc >= f0 && fc <= f1 {
                    let frac = ((fc / f0).log10() / (f1 / f0).log10()).clamp(0.0, 1.0) as f32;
                    let cx_line = gx as f32 + frac * gw as f32;
                    let y_m3 = gy as f32
                        + (1.0 - ((-3.0 - min_db) / (max_db - min_db)) as f32) * gh as f32;
                    c.draw_dashed_segment(
                        cx_line,
                        gy as f32 + 2.0,
                        cx_line,
                        (gy + gh - 2) as f32,
                        0.8,
                        (255, 114, 152),
                        0.75,
                        4.0,
                        3.0,
                    );
                    c.draw_aa_circle(cx_line, y_m3, 3.6, (255, 114, 152), 1.0);
                    let fc_txt = format!("-3dB {}", format_eng(fc, "Hz"));
                    let pill_w = (fc_txt.len() as f32 * 6.0 + 10.0).min(130.0);
                    let px = (cx_line + 6.0).min((gx + gw) as f32 - pill_w - 4.0);
                    let py = (y_m3 - 18.0).max(gy as f32 + 4.0);
                    c.fill_rounded_rect(px, py, pill_w, 15.0, 3.0, (32, 18, 28), 0.92);
                    c.draw_text(px as i32 + 5, py as i32 + 4, &fc_txt, (255, 158, 186), 1);
                }
            }
        }

        c.draw_text(x + 6, gy + 2, "+10dB", (118, 152, 184), 1);
        c.draw_text(x + 6, gy + gh - 10, "-40dB", (118, 152, 184), 1);
        c.draw_text(gx + gw - 30, gy + 2, "0deg", (236, 178, 72), 1);
        c.draw_text(gx + gw - 38, gy + gh - 10, "-180d", (236, 178, 72), 1);

        // Legend + -3 dB cutoff readout
        let mut lx = gx + 4;
        for (net, col) in plotted.iter().take(4) {
            c.fill_rect(lx, gy + gh + 14, 10, 8, *col, 1.0);
            let fc = ac
                .cutoff_hz
                .get(net)
                .map(|f| format!("{} fc={}", net, format_eng(*f, "Hz")))
                .unwrap_or_else(|| net.clone());
            c.draw_text(lx + 14, gy + gh + 14, &fc, (214, 228, 242), 1);
            lx += 142;
        }
    } else if let Some(tr) = &b.sim.tran {
        // Compute global Y scale across plotted nets
        let mut y_lo = 0.0f64;
        let mut y_hi = 1.0f64;
        for ys in tr.nets.values() {
            for &v in ys {
                y_lo = y_lo.min(v);
                y_hi = y_hi.max(v);
            }
        }
        let margin = (y_hi - y_lo).max(0.5) * 0.12;
        y_lo -= margin;
        y_hi += margin;

        let mut plotted = Vec::new();
        for (idx, (net, ys)) in tr.nets.iter().take(4).enumerate() {
            if ys.len() < 2 {
                continue;
            }
            let col = palette[idx % palette.len()];
            plotted.push((net.clone(), col));
            let stride = (ys.len() / 320).max(1);
            let mut prev_pt: Option<(f32, f32)> = None;
            let mut i = 0usize;
            while i < ys.len() {
                let px = gx as f32 + (i as f32 / (ys.len() - 1) as f32) * gw as f32;
                let py = gy as f32 + (1.0 - ((ys[i] - y_lo) / (y_hi - y_lo)) as f32) * gh as f32;
                if let Some((px0, py0)) = prev_pt {
                    c.draw_aa_segment(px0, py0, px, py, 1.4, col, 1.0, true);
                }
                prev_pt = Some((px, py));
                i += stride;
            }
        }

        c.draw_text(x + 6, gy + 2, &format!("{:.1}V", y_hi), (110, 138, 166), 1);
        c.draw_text(
            x + 6,
            gy + gh - 10,
            &format!("{:.1}V", y_lo),
            (110, 138, 166),
            1,
        );
        let mut lx = gx + 4;
        for (net, col) in &plotted {
            let dc = b.sim.dc_nodes.get(net).copied().unwrap_or(0.0);
            c.fill_rect(lx, gy + gh + 14, 10, 8, *col, 1.0);
            let txt = format!("{} {:.2}V", net.to_ascii_uppercase(), dc);
            c.draw_text(lx + 14, gy + gh + 14, &txt, (210, 224, 238), 1);
            lx += 130;
        }
    } else {
        // DC-only horizontal bar readout inside scope
        let max_v = b
            .sim
            .dc_nodes
            .values()
            .fold(1.0f64, |acc, &v| acc.max(v.abs()));
        let mut row_y = gy + 20;
        for (idx, (net, &v)) in b.sim.dc_nodes.iter().take(6).enumerate() {
            let col = palette[idx % palette.len()];
            let bar_w = (((v.abs() / max_v) * (gw - 150) as f64) as i32).max(4);
            c.draw_text(
                gx + 10,
                row_y + 4,
                &net.to_ascii_uppercase(),
                (200, 214, 228),
                1,
            );
            c.fill_rounded_rect(
                (gx + 90) as f32,
                row_y as f32,
                bar_w as f32,
                16.0,
                2.0,
                col,
                0.9,
            );
            c.draw_text(
                gx + 98 + bar_w,
                row_y + 4,
                &format!("{:.3}V", v),
                (235, 242, 248),
                1,
            );
            row_y += 32;
        }
    }
}

fn draw_panel_xray_scorecard(c: &mut Canvas, b: &EvalBundle, x: i32, y: i32, w: i32, h: i32) {
    draw_panel_frame(
        c,
        x,
        y,
        w,
        h,
        "Copper + IPC-2221 Thermal X-Ray  |  Hardware Contracts",
    );

    // Upper half: F.Cu (red) / B.Cu (blue) copper & thermal X-Ray
    let map_h = (h as f32 * 0.52) as i32;
    let pad = 18.0f32;
    let scale = (((w as f32) - pad * 2.0) / b.spec.width_mm as f32)
        .min(((map_h as f32) - 20.0) / b.spec.height_mm as f32);
    let bw = b.spec.width_mm as f32 * scale;
    let bh = b.spec.height_mm as f32 * scale;
    let ox = x as f32 + (w as f32 - bw) * 0.5;
    let oy = y as f32 + 32.0 + (map_h as f32 - 12.0 - bh) * 0.5;

    c.fill_rect(ox as i32, oy as i32, bw as i32, bh as i32, (8, 12, 18), 1.0);
    c.stroke_rect(
        ox as i32,
        oy as i32,
        bw as i32,
        bh as i32,
        (72, 92, 118),
        1.0,
    );

    for layer in [1u8, 0u8] {
        for t in &b.routed.traces {
            if t.layer != layer {
                continue;
            }
            let cur_ma = b.sim.net_peak_current.get(&t.net).copied().unwrap_or(0.0) * 1e3;
            let col = if cur_ma > 40.0 {
                (255, 168, 48) // warm thermal load highlight
            } else if layer == 0 {
                (238, 86, 86) // F.Cu crimson
            } else {
                (66, 152, 245) // B.Cu cobalt
            };
            c.draw_aa_segment(
                ox + t.x1 as f32 * scale,
                oy + t.y1 as f32 * scale,
                ox + t.x2 as f32 * scale,
                oy + t.y2 as f32 * scale,
                ((t.width_mm as f32 * scale) * 0.5).max(1.4),
                col,
                0.95,
                cur_ma > 40.0,
            );
        }
    }
    for v in &b.routed.vias {
        c.draw_aa_circle(
            ox + v.x_mm as f32 * scale,
            oy + v.y_mm as f32 * scale,
            2.6,
            (238, 206, 102),
            1.0,
        );
    }
    // Thermal hotspot glow on any DRC-THERMAL-PACKAGE overloaded component
    for f in &b.drc {
        if f.rule_id == "DRC-THERMAL-PACKAGE" {
            if let Some(comp) = b.spec.components.iter().find(|c| c.id == f.target) {
                c.draw_glow(
                    ox + comp.x_mm as f32 * scale,
                    oy + comp.y_mm as f32 * scale,
                    18.0,
                    (255, 82, 42),
                    0.95,
                );
            }
        }
    }

    // Lower half: Contract & DRC Scorecard
    let mut sy = y + 32 + map_h + 6;
    c.fill_rect(x + 12, sy - 6, w - 24, 1, (35, 48, 66), 1.0);
    let z0 = ipc2141_microstrip_z0_ohm(b.spec.trace_width_mm, b.spec.layers);
    let summary = format!(
        "DRC={}  Unrouted={}  Trace={:.1}mm  Z0={:.0} ohm  PeakI={}",
        b.drc.len(),
        b.routed.unrouted.len(),
        b.routed.total_trace_mm,
        z0,
        format_eng(
            b.sim
                .net_peak_current
                .values()
                .copied()
                .fold(0.0f64, f64::max),
            "A"
        )
    );
    c.draw_text(x + 16, sy + 2, &summary, (152, 196, 238), 1);
    sy += 20;

    for ct in b.contracts.iter().take(5) {
        let (tag, col) = if ct.passed {
            ("PASS", (54, 212, 114))
        } else {
            ("FAIL", (248, 86, 86))
        };
        c.fill_rounded_rect((x + 14) as f32, (sy - 2) as f32, 34.0, 12.0, 2.0, col, 0.22);
        c.draw_text(x + 18, sy, tag, col, 1);
        let msg: String = ct.message.chars().take(68).collect();
        c.draw_text(x + 56, sy, &msg, (218, 228, 238), 1);
        sy += 18;
    }
    if !b.drc.is_empty() && sy < y + h - 14 {
        let first = &b.drc[0];
        let dtxt: String = format!("{} {}", first.rule_id, first.target)
            .chars()
            .take(68)
            .collect();
        c.draw_text(x + 16, sy, &dtxt, (255, 118, 92), 1);
    }
}

fn glyph_5x8(ch: char) -> [u8; 8] {
    match ch {
        'a' => [
            0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111, 0b00000,
        ],
        'b' => [
            0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b11110, 0b00000,
        ],
        'c' => [
            0b00000, 0b00000, 0b01110, 0b10001, 0b10000, 0b10001, 0b01110, 0b00000,
        ],
        'd' => [
            0b00001, 0b00001, 0b01111, 0b10001, 0b10001, 0b10001, 0b01111, 0b00000,
        ],
        'e' => [
            0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110, 0b00000,
        ],
        'f' => [
            0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000, 0b00000,
        ],
        'g' => [
            0b00000, 0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110,
        ],
        'h' => [
            0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b00000,
        ],
        'i' => [
            0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110, 0b00000,
        ],
        'j' => [
            0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'k' => [
            0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b00000,
        ],
        'l' => [
            0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110, 0b00000,
        ],
        'm' => [
            0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10101, 0b10001, 0b00000,
        ],
        'n' => [
            0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b00000,
        ],
        'o' => [
            0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110, 0b00000,
        ],
        'p' => [
            0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000,
        ],
        'q' => [
            0b00000, 0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001,
        ],
        'r' => [
            0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000, 0b00000,
        ],
        's' => [
            0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110, 0b00000,
        ],
        't' => [
            0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110, 0b00000,
        ],
        'u' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101, 0b00000,
        ],
        'v' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100, 0b00000,
        ],
        'w' => [
            0b00000, 0b00000, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010, 0b00000,
        ],
        'x' => [
            0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b00000,
        ],
        'y' => [
            0b00000, 0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b10001, 0b01110,
        ],
        'z' => [
            0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111, 0b00000,
        ],
        other => {
            let g = glyph_5x7(other);
            [g[0], g[1], g[2], g[3], g[4], g[5], g[6], 0]
        }
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        ',' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00100, 0b01000,
        ],
        ':' => [
            0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        '=' => [
            0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
        ],
        '_' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
        ],
        '/' => [
            0b00001, 0b00010, 0b00100, 0b00100, 0b01000, 0b10000, 0b00000,
        ],
        '|' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        '(' => [
            0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
        ],
        ')' => [
            0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
        ],
        '&' => [
            0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101,
        ],
        '%' => [
            0b11001, 0b11010, 0b00100, 0b00100, 0b01011, 0b10011, 0b00000,
        ],
        '<' => [
            0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010,
        ],
        '>' => [
            0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000,
        ],
        _ => [0, 0, 0, 0, 0, 0, 0],
    }
}
