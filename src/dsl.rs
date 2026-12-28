//! Declarative `.kirc` circuit & PCB board language parser, IPC-7351 footprint library,
//! engineering unit parser, and standard SPICE `.cir` netlist importer.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolderMask {
    Emerald,
    MatteBlack,
    RoyalBlue,
    CherryRed,
}

impl SolderMask {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "matte_black" | "black" => Self::MatteBlack,
            "royal_blue" | "blue" => Self::RoyalBlue,
            "cherry_red" | "red" => Self::CherryRed,
            _ => Self::Emerald,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Emerald => "emerald",
            Self::MatteBlack => "matte_black",
            Self::RoyalBlue => "royal_blue",
            Self::CherryRed => "cherry_red",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedColor {
    Emerald,
    Amber,
    Red,
    Blue,
    White,
}

impl LedColor {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "amber" | "yellow" | "orange" => Self::Amber,
            "red" => Self::Red,
            "blue" | "cyan" => Self::Blue,
            "white" => Self::White,
            _ => Self::Emerald,
        }
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        match self {
            Self::Emerald => (56, 245, 130),
            Self::Amber => (255, 184, 48),
            Self::Red => (255, 68, 68),
            Self::Blue => (70, 175, 255),
            Self::White => (240, 248, 255),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Smd0402,
    Smd0603,
    Smd0805,
    Smd1206,
    Sot23,
    Sot223,
    Soic8,
    Qfn16,
    UsbC,
    Hdr2,
    Hdr4,
    Dip8,
    Virtual,
}

#[derive(Debug, Clone, Copy)]
pub struct PadDef {
    pub num: usize,
    pub dx: f64, // mm relative to component center
    pub dy: f64,
    pub w: f64,
    pub h: f64,
    pub drill: f64, // 0.0 for SMD, >0 for through-hole
}

#[derive(Debug, Clone)]
pub struct FootprintGeom {
    pub body_w: f64,
    pub body_h: f64,
    pub height_mm: f64,
    pub power_limit_w: f64,
    pub pads: Vec<PadDef>,
}

impl Package {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().replace('-', "_").as_str() {
            "0402" | "SMD0402" | "R0402" | "C0402" => Self::Smd0402,
            "0603" | "SMD0603" | "R0603" | "C0603" => Self::Smd0603,
            "0805" | "SMD0805" | "R0805" | "C0805" => Self::Smd0805,
            "1206" | "SMD1206" | "R1206" | "C1206" => Self::Smd1206,
            "SOT23" | "SOT_23" => Self::Sot23,
            "SOT223" | "SOT_223" => Self::Sot223,
            "SOIC8" | "SOIC_8" => Self::Soic8,
            "QFN16" | "QFN_16" => Self::Qfn16,
            "USB_C" | "USBC" | "USB_C_6P" => Self::UsbC,
            "HDR2" | "PINHDR_1X2" | "J2" => Self::Hdr2,
            "HDR4" | "PINHDR_1X4" | "J4" => Self::Hdr4,
            "DIP8" | "DIP_8" => Self::Dip8,
            "VIRTUAL" | "NONE" => Self::Virtual,
            _ => Self::Smd0603,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Smd0402 => "0402",
            Self::Smd0603 => "0603",
            Self::Smd0805 => "0805",
            Self::Smd1206 => "1206",
            Self::Sot23 => "SOT-23",
            Self::Sot223 => "SOT-223",
            Self::Soic8 => "SOIC-8",
            Self::Qfn16 => "QFN-16",
            Self::UsbC => "USB-C",
            Self::Hdr2 => "HDR-1x2",
            Self::Hdr4 => "HDR-1x4",
            Self::Dip8 => "DIP-8",
            Self::Virtual => "VIRTUAL",
        }
    }

    pub fn geometry(&self) -> FootprintGeom {
        match self {
            Self::Smd0402 => FootprintGeom {
                body_w: 1.6,
                body_h: 0.9,
                height_mm: 0.45,
                power_limit_w: 0.0625,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -0.6,
                        dy: 0.0,
                        w: 0.6,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 0.6,
                        dy: 0.0,
                        w: 0.6,
                        h: 0.65,
                        drill: 0.0,
                    },
                ],
            },
            Self::Smd0603 => FootprintGeom {
                body_w: 2.4,
                body_h: 1.3,
                height_mm: 0.65,
                power_limit_w: 0.10,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -0.85,
                        dy: 0.0,
                        w: 0.85,
                        h: 0.95,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 0.85,
                        dy: 0.0,
                        w: 0.85,
                        h: 0.95,
                        drill: 0.0,
                    },
                ],
            },
            Self::Smd0805 => FootprintGeom {
                body_w: 3.1,
                body_h: 1.7,
                height_mm: 0.95,
                power_limit_w: 0.125,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -1.05,
                        dy: 0.0,
                        w: 1.0,
                        h: 1.3,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 1.05,
                        dy: 0.0,
                        w: 1.0,
                        h: 1.3,
                        drill: 0.0,
                    },
                ],
            },
            Self::Smd1206 => FootprintGeom {
                body_w: 4.3,
                body_h: 2.1,
                height_mm: 1.2,
                power_limit_w: 0.25,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -1.55,
                        dy: 0.0,
                        w: 1.15,
                        h: 1.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 1.55,
                        dy: 0.0,
                        w: 1.15,
                        h: 1.65,
                        drill: 0.0,
                    },
                ],
            },
            Self::Sot23 => FootprintGeom {
                body_w: 3.2,
                body_h: 2.8,
                height_mm: 1.1,
                power_limit_w: 0.35,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -0.95,
                        dy: 1.1,
                        w: 0.75,
                        h: 0.95,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 0.95,
                        dy: 1.1,
                        w: 0.75,
                        h: 0.95,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 3,
                        dx: 0.0,
                        dy: -1.1,
                        w: 0.75,
                        h: 0.95,
                        drill: 0.0,
                    },
                ],
            },
            Self::Sot223 => FootprintGeom {
                body_w: 6.8,
                body_h: 6.4,
                height_mm: 1.8,
                power_limit_w: 1.5,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -2.3,
                        dy: 2.7,
                        w: 1.1,
                        h: 1.5,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 0.0,
                        dy: 2.7,
                        w: 1.1,
                        h: 1.5,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 3,
                        dx: 2.3,
                        dy: 2.7,
                        w: 1.1,
                        h: 1.5,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 4,
                        dx: 0.0,
                        dy: -2.7,
                        w: 3.4,
                        h: 1.8,
                        drill: 0.0,
                    },
                ],
            },
            Self::Soic8 => FootprintGeom {
                body_w: 5.8,
                body_h: 5.4,
                height_mm: 1.6,
                power_limit_w: 0.5,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -2.6,
                        dy: -1.905,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: -2.6,
                        dy: -0.635,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 3,
                        dx: -2.6,
                        dy: 0.635,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 4,
                        dx: -2.6,
                        dy: 1.905,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 5,
                        dx: 2.6,
                        dy: 1.905,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 6,
                        dx: 2.6,
                        dy: 0.635,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 7,
                        dx: 2.6,
                        dy: -0.635,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 8,
                        dx: 2.6,
                        dy: -1.905,
                        w: 1.3,
                        h: 0.65,
                        drill: 0.0,
                    },
                ],
            },
            Self::Qfn16 => FootprintGeom {
                body_w: 4.8,
                body_h: 4.8,
                height_mm: 0.9,
                power_limit_w: 1.0,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -2.1,
                        dy: -1.2,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: -2.1,
                        dy: -0.4,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 3,
                        dx: -2.1,
                        dy: 0.4,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 4,
                        dx: -2.1,
                        dy: 1.2,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 5,
                        dx: 2.1,
                        dy: 1.2,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 6,
                        dx: 2.1,
                        dy: 0.4,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 7,
                        dx: 2.1,
                        dy: -0.4,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 8,
                        dx: 2.1,
                        dy: -1.2,
                        w: 0.8,
                        h: 0.45,
                        drill: 0.0,
                    },
                ],
            },
            Self::UsbC => FootprintGeom {
                body_w: 7.4,
                body_h: 9.0,
                height_mm: 3.2,
                power_limit_w: 15.0,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: 3.2,
                        dy: -2.25,
                        w: 1.2,
                        h: 0.9,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 2,
                        dx: 3.2,
                        dy: -0.75,
                        w: 1.2,
                        h: 0.9,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 3,
                        dx: 3.2,
                        dy: 0.75,
                        w: 1.2,
                        h: 0.9,
                        drill: 0.0,
                    },
                    PadDef {
                        num: 4,
                        dx: 3.2,
                        dy: 2.25,
                        w: 1.2,
                        h: 0.9,
                        drill: 0.0,
                    },
                ],
            },
            Self::Hdr2 => FootprintGeom {
                body_w: 3.0,
                body_h: 5.4,
                height_mm: 6.0,
                power_limit_w: 10.0,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: 0.0,
                        dy: -1.27,
                        w: 1.7,
                        h: 1.7,
                        drill: 0.9,
                    },
                    PadDef {
                        num: 2,
                        dx: 0.0,
                        dy: 1.27,
                        w: 1.7,
                        h: 1.7,
                        drill: 0.9,
                    },
                ],
            },
            Self::Hdr4 => FootprintGeom {
                body_w: 3.0,
                body_h: 10.4,
                height_mm: 6.0,
                power_limit_w: 10.0,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: 0.0,
                        dy: -3.81,
                        w: 1.7,
                        h: 1.7,
                        drill: 0.9,
                    },
                    PadDef {
                        num: 2,
                        dx: 0.0,
                        dy: -1.27,
                        w: 1.7,
                        h: 1.7,
                        drill: 0.9,
                    },
                    PadDef {
                        num: 3,
                        dx: 0.0,
                        dy: 1.27,
                        w: 1.7,
                        h: 1.7,
                        drill: 0.9,
                    },
                    PadDef {
                        num: 4,
                        dx: 0.0,
                        dy: 3.81,
                        w: 1.7,
                        h: 1.7,
                        drill: 0.9,
                    },
                ],
            },
            Self::Dip8 => FootprintGeom {
                body_w: 9.2,
                body_h: 10.2,
                height_mm: 3.5,
                power_limit_w: 1.0,
                pads: vec![
                    PadDef {
                        num: 1,
                        dx: -3.81,
                        dy: -3.81,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 2,
                        dx: -3.81,
                        dy: -1.27,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 3,
                        dx: -3.81,
                        dy: 1.27,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 4,
                        dx: -3.81,
                        dy: 3.81,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 5,
                        dx: 3.81,
                        dy: 3.81,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 6,
                        dx: 3.81,
                        dy: 1.27,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 7,
                        dx: 3.81,
                        dy: -1.27,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                    PadDef {
                        num: 8,
                        dx: 3.81,
                        dy: -3.81,
                        w: 1.6,
                        h: 1.6,
                        drill: 0.8,
                    },
                ],
            },
            Self::Virtual => FootprintGeom {
                body_w: 0.0,
                body_h: 0.0,
                height_mm: 0.0,
                power_limit_w: 1e9,
                pads: Vec::new(),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub enum Waveform {
    Dc(f64),
    Pulse {
        v1: f64,
        v2: f64,
        period: f64,
        width: f64,
    },
    Sine {
        offset: f64,
        amp: f64,
        freq: f64,
    },
}

impl Waveform {
    pub fn eval_at(&self, t: f64) -> f64 {
        match *self {
            Waveform::Dc(v) => v,
            Waveform::Pulse {
                v1,
                v2,
                period,
                width,
            } => {
                if period <= 0.0 {
                    v2
                } else {
                    let phase = t % period;
                    if phase < width {
                        v2
                    } else {
                        v1
                    }
                }
            }
            Waveform::Sine { offset, amp, freq } => {
                offset + amp * (2.0 * std::f64::consts::PI * freq * t).sin()
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum CompKind {
    VSource {
        dc: f64,
        wave: Waveform,
        ac_mag: f64,
    },
    ISource {
        dc: f64,
    },
    Resistor {
        ohms: f64,
    },
    Capacitor {
        farads: f64,
    },
    Inductor {
        henries: f64,
    },
    Diode {
        is_sat: f64,
        n_ideal: f64,
        vf_nom: f64,
    },
    Led {
        color: LedColor,
        is_sat: f64,
        n_ideal: f64,
        vf_nom: f64,
    },
    Ldo {
        vout_target: f64,
        dropout: f64,
    },
    OpAmp {
        gain: f64,
    },
    MosfetN {
        vth: f64,
        kp: f64,
    },
    Zener {
        vz: f64,
        is_sat: f64,
        n_ideal: f64,
        vf_nom: f64,
    },
    BjtNpn {
        beta: f64,
        vbe_on: f64,
        vce_sat: f64,
    },
    Connector,
}

#[derive(Debug, Clone)]
pub struct Component {
    pub id: String,
    pub kind: CompKind,
    pub package: Package,
    pub x_mm: f64,
    pub y_mm: f64,
    pub rot_deg: i32,
    pub placed_explicit: bool,
    /// Ordered pin-to-net connections matching footprint pad indices (1-based).
    pub pins: Vec<String>,
    pub value_label: String,
}

#[derive(Debug, Clone)]
pub struct TranConfig {
    pub dt: f64,
    pub stop: f64,
}

#[derive(Debug, Clone)]
pub struct AcConfig {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub points: usize,
}

#[derive(Debug, Clone)]
pub struct AssertStmt {
    pub raw_expr: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct BoardSpec {
    pub name: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub layers: usize,
    pub mask: SolderMask,
    pub trace_width_mm: f64,
    pub clearance_mm: f64,
    pub components: Vec<Component>,
    pub tran: Option<TranConfig>,
    pub ac: Option<AcConfig>,
    pub asserts: Vec<AssertStmt>,
}

/// Parse engineering unit strings like `4.7k`, `10u`, `220n`, `330`, `50mA`, `20us`, `1.5MHz`, `42mm`.
pub fn parse_eng_value(raw: &str) -> Result<f64, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("empty numeric value".to_string());
    }
    let bytes = s.as_bytes();
    let mut num_end = 0usize;
    if num_end < bytes.len() && matches!(bytes[num_end], b'+' | b'-') {
        num_end += 1;
    }
    let mut seen_dot = false;
    while num_end < bytes.len() {
        let b = bytes[num_end];
        if b.is_ascii_digit() {
            num_end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            num_end += 1;
        } else if (b == b'e' || b == b'E')
            && num_end + 1 < bytes.len()
            && (bytes[num_end + 1].is_ascii_digit()
                || ((bytes[num_end + 1] == b'+' || bytes[num_end + 1] == b'-')
                    && num_end + 2 < bytes.len()
                    && bytes[num_end + 2].is_ascii_digit()))
        {
            num_end += 1;
            if bytes[num_end] == b'+' || bytes[num_end] == b'-' {
                num_end += 1;
            }
            while num_end < bytes.len() && bytes[num_end].is_ascii_digit() {
                num_end += 1;
            }
            break;
        } else {
            break;
        }
    }
    let num_part = &s[..num_end];
    let unit_part = s[num_end..].trim();
    let base: f64 = num_part
        .parse()
        .map_err(|_| format!("invalid number '{}'", raw))?;
    if unit_part.is_empty() {
        return Ok(base);
    }

    // Special millimeter unit: keep raw mm value for coordinates/dimensions.
    if unit_part.eq_ignore_ascii_case("mm") {
        return Ok(base);
    }
    let low = unit_part.to_ascii_lowercase();
    let mult = if low.starts_with("meg") || unit_part.starts_with('M') {
        1e6
    } else if low.starts_with('g') {
        1e9
    } else if low.starts_with('k') {
        1e3
    } else if low.starts_with('m') {
        1e-3
    } else if low.starts_with('u')
        || unit_part.starts_with('\u{00b5}')
        || unit_part.starts_with('\u{03bc}')
    {
        1e-6
    } else if low.starts_with('n') {
        1e-9
    } else if low.starts_with('p') {
        1e-12
    } else if low.starts_with('f') && !low.starts_with("farad") && low.len() > 1 {
        1e-15
    } else {
        // Plain units: V, A, W, Hz, s, F, H, ohm
        1.0
    };
    Ok(base * mult)
}

pub fn format_eng(val: f64, unit: &str) -> String {
    let a = val.abs();
    if a == 0.0 {
        return format!("0{}", unit);
    }
    if a >= 1e6 {
        format!("{:.2}M{}", val / 1e6, unit)
    } else if a >= 1e3 {
        format!("{:.2}k{}", val / 1e3, unit)
    } else if a >= 1.0 {
        format!("{:.2}{}", val, unit)
    } else if a >= 1e-3 {
        format!("{:.2}m{}", val * 1e3, unit)
    } else if a >= 1e-6 {
        format!("{:.2}u{}", val * 1e6, unit)
    } else if a >= 1e-9 {
        format!("{:.2}n{}", val * 1e9, unit)
    } else {
        format!("{:.2}p{}", val * 1e12, unit)
    }
}

/// Normalize net name so GND / 0 / gnd all alias to canonical "GND".
pub fn normalize_net(raw: &str) -> String {
    let clean = raw.trim().trim_matches('"').trim_matches('\'');
    if clean == "0" || clean.eq_ignore_ascii_case("gnd") || clean.eq_ignore_ascii_case("vss") {
        "GND".to_string()
    } else {
        clean.to_string()
    }
}

/// Parse a `.kirc` board specification (or auto-import a raw SPICE `.cir` netlist).
pub fn parse_board(src: &str) -> Result<BoardSpec, String> {
    let trimmed = src.trim_start();
    if !trimmed.contains("board ")
        && (trimmed.starts_with('*') || trimmed.contains(".tran") || trimmed.contains(".op"))
    {
        let converted = import_spice_cir(src)?;
        return parse_kirc_board(&converted);
    }
    parse_kirc_board(src)
}

fn parse_kirc_board(src: &str) -> Result<BoardSpec, String> {
    let mut name = "untitled".to_string();
    let mut width_mm = 48.0f64;
    let mut height_mm = 32.0f64;
    let mut layers = 2usize;
    let mut mask = SolderMask::Emerald;
    let mut trace_width_mm = 0.25f64;
    let mut clearance_mm = 0.15f64;

    let mut net_aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut components: Vec<Component> = Vec::new();
    let mut tran: Option<TranConfig> = None;
    let mut ac: Option<AcConfig> = None;
    let mut asserts: Vec<AssertStmt> = Vec::new();

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() || line == "}" {
            continue;
        }
        if line.starts_with("board ") {
            let hdr = line.trim_end_matches('{').trim();
            if let Some(q1) = hdr.find('"') {
                if let Some(q2) = hdr[q1 + 1..].find('"') {
                    name = hdr[q1 + 1..q1 + 1 + q2].to_string();
                }
            }
            let kv = parse_header_attrs(hdr);
            if let Some(sz) = kv.get("size") {
                if let Some((w, h)) = parse_pair_mm(sz) {
                    width_mm = w.clamp(12.0, 200.0);
                    height_mm = h.clamp(12.0, 200.0);
                }
            }
            if let Some(l) = kv.get("layers") {
                layers = l.parse::<usize>().unwrap_or(2).clamp(1, 4);
            }
            if let Some(m) = kv.get("mask") {
                mask = SolderMask::parse(m);
            }
            if let Some(tw) = kv.get("trace") {
                if let Ok(v) = parse_eng_value(tw) {
                    trace_width_mm = v.clamp(0.127, 2.0);
                }
            }
            if let Some(cl) = kv.get("clearance") {
                if let Ok(v) = parse_eng_value(cl) {
                    clearance_mm = v.clamp(0.10, 1.0);
                }
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix("sim ") {
            let rest = rest.trim();
            if let Some(inner) = strip_call(rest, "tran") {
                let args = parse_call_args(inner);
                let dt = args
                    .kv
                    .get("dt")
                    .and_then(|v| parse_eng_value(v).ok())
                    .unwrap_or(20e-6);
                let stop = args
                    .kv
                    .get("stop")
                    .and_then(|v| parse_eng_value(v).ok())
                    .unwrap_or(5e-3);
                tran = Some(TranConfig { dt, stop });
            } else if let Some(inner) = strip_call(rest, "ac") {
                let args = parse_call_args(inner);
                let start_hz = args
                    .kv
                    .get("start")
                    .and_then(|v| parse_eng_value(v).ok())
                    .unwrap_or(10.0);
                let stop_hz = args
                    .kv
                    .get("stop")
                    .and_then(|v| parse_eng_value(v).ok())
                    .unwrap_or(1e6);
                let points = args
                    .kv
                    .get("points")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(60)
                    .clamp(10, 240);
                ac = Some(AcConfig {
                    start_hz,
                    stop_hz,
                    points,
                });
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix("assert ") {
            let (expr, msg) = split_assert_message(rest.trim());
            asserts.push(AssertStmt {
                raw_expr: expr,
                message: msg,
            });
            continue;
        }

        // Optional `alias = call(...)` or bare `call(...)`
        let (lhs_opt, rhs) = if let Some((l, r)) = split_top_level_eq(line) {
            (Some(l.trim()), r.trim())
        } else {
            (None, line)
        };

        if let Some(inner) = strip_call(rhs, "net") {
            let target = normalize_net(inner);
            if let Some(alias) = lhs_opt {
                net_aliases.insert(alias.to_string(), target);
            }
            continue;
        }

        let Some(lp) = rhs.find('(') else {
            return Err(format!(
                "line {}: expected component call, got '{}'",
                line_idx + 1,
                line
            ));
        };
        let Some(rp) = rhs.rfind(')') else {
            return Err(format!("line {}: missing ')' in '{}'", line_idx + 1, line));
        };
        let fn_name = rhs[..lp].trim().to_ascii_lowercase();
        let args = parse_call_args(&rhs[lp + 1..rp]);

        let resolve_net = |raw: &str| -> String {
            let clean = raw.trim().trim_matches('"').trim_matches('\'');
            if let Some(mapped) = net_aliases.get(clean) {
                mapped.clone()
            } else {
                normalize_net(clean)
            }
        };

        if fn_name == "rc_pi_filter" {
            let id = args
                .pos
                .first()
                .map(|s| s.trim_matches('"').to_string())
                .or_else(|| lhs_opt.map(|s| s.to_ascii_uppercase()))
                .unwrap_or_else(|| format!("PI{}", components.len() + 1));
            let n_in = resolve_net(args.kv.get("in").map(|s| s.as_str()).unwrap_or("VIN"));
            let n_out = resolve_net(args.kv.get("out").map(|s| s.as_str()).unwrap_or("VOUT"));
            let n_gnd = resolve_net(args.kv.get("gnd").map(|s| s.as_str()).unwrap_or("GND"));
            let r_val = args
                .kv
                .get("r")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(50.0);
            let c1_val = args
                .kv
                .get("c1")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(100e-9);
            let c2_val = args
                .kv
                .get("c2")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(100e-9);
            let (cx, cy, placed) = if let Some(at) = args.kv.get("at") {
                let (x, y) = parse_pair_mm(at).ok_or_else(|| {
                    format!("line {}: invalid at={} coordinate", line_idx + 1, at)
                })?;
                (x, y, true)
            } else {
                (0.0, 0.0, false)
            };
            components.push(Component {
                id: format!("{}_C1", id),
                kind: CompKind::Capacitor { farads: c1_val },
                package: Package::Smd0603,
                x_mm: if placed { (cx - 6.0).max(4.0) } else { 0.0 },
                y_mm: if placed {
                    (cy + 4.0).min(height_mm - 4.0)
                } else {
                    0.0
                },
                rot_deg: 0,
                placed_explicit: placed,
                pins: vec![n_in.clone(), n_gnd.clone()],
                value_label: format_eng(c1_val, "F"),
            });
            components.push(Component {
                id: format!("{}_R1", id),
                kind: CompKind::Resistor { ohms: r_val },
                package: Package::Smd0603,
                x_mm: cx,
                y_mm: cy,
                rot_deg: 0,
                placed_explicit: placed,
                pins: vec![n_in, n_out.clone()],
                value_label: format_eng(r_val, "R"),
            });
            components.push(Component {
                id: format!("{}_C2", id),
                kind: CompKind::Capacitor { farads: c2_val },
                package: Package::Smd0603,
                x_mm: if placed {
                    (cx + 6.0).min(width_mm - 4.0)
                } else {
                    0.0
                },
                y_mm: if placed {
                    (cy + 4.0).min(height_mm - 4.0)
                } else {
                    0.0
                },
                rot_deg: 0,
                placed_explicit: placed,
                pins: vec![n_out, n_gnd],
                value_label: format_eng(c2_val, "F"),
            });
            continue;
        }
        if fn_name == "esd_clamp" {
            let id = args
                .pos
                .first()
                .map(|s| s.trim_matches('"').to_string())
                .or_else(|| lhs_opt.map(|s| s.to_ascii_uppercase()))
                .unwrap_or_else(|| format!("ESD{}", components.len() + 1));
            let n_sig = resolve_net(args.kv.get("sig").map(|s| s.as_str()).unwrap_or("VIN"));
            let n_vcc = resolve_net(args.kv.get("vcc").map(|s| s.as_str()).unwrap_or("V3V3"));
            let n_gnd = resolve_net(args.kv.get("gnd").map(|s| s.as_str()).unwrap_or("GND"));
            let (cx, cy, placed) = if let Some(at) = args.kv.get("at") {
                let (x, y) = parse_pair_mm(at).ok_or_else(|| {
                    format!("line {}: invalid at={} coordinate", line_idx + 1, at)
                })?;
                (x, y, true)
            } else {
                (0.0, 0.0, false)
            };
            let is_sat = is_from_vf(0.7, 1.5, 0.010);
            components.push(Component {
                id: format!("{}_DHI", id),
                kind: CompKind::Diode {
                    is_sat,
                    n_ideal: 1.5,
                    vf_nom: 0.7,
                },
                package: Package::Smd0603,
                x_mm: cx,
                y_mm: if placed { (cy - 3.5).max(4.0) } else { 0.0 },
                rot_deg: 0,
                placed_explicit: placed,
                pins: vec![n_sig.clone(), n_vcc],
                value_label: "ESD-HI".to_string(),
            });
            components.push(Component {
                id: format!("{}_DLO", id),
                kind: CompKind::Diode {
                    is_sat,
                    n_ideal: 1.5,
                    vf_nom: 0.7,
                },
                package: Package::Smd0603,
                x_mm: cx,
                y_mm: if placed {
                    (cy + 3.5).min(height_mm - 4.0)
                } else {
                    0.0
                },
                rot_deg: 0,
                placed_explicit: placed,
                pins: vec![n_gnd, n_sig],
                value_label: "ESD-LO".to_string(),
            });
            continue;
        }

        let comp = build_component(&fn_name, &args, lhs_opt, &resolve_net, line_idx + 1)?;
        components.push(comp);
    }

    if components.is_empty() {
        return Err("board contains no components".to_string());
    }

    // Deterministic auto-placement for any physical component without explicit `at=(x, y)`.
    auto_place_unplaced(&mut components, width_mm, height_mm);

    Ok(BoardSpec {
        name,
        width_mm,
        height_mm,
        layers,
        mask,
        trace_width_mm,
        clearance_mm,
        components,
        tran,
        ac,
        asserts,
    })
}

fn auto_place_unplaced(components: &mut [Component], w: f64, h: f64) {
    let unplaced_indices: Vec<usize> = components
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.placed_explicit && c.package != Package::Virtual)
        .map(|(i, _)| i)
        .collect();
    if unplaced_indices.is_empty() {
        return;
    }
    let cols = ((unplaced_indices.len() as f64).sqrt().ceil() as usize).max(2);
    let rows = unplaced_indices.len().div_ceil(cols).max(1);
    let margin_x = 7.0f64.min(w * 0.2);
    let margin_y = 6.0f64.min(h * 0.2);
    let usable_w = (w - 2.0 * margin_x).max(6.0);
    let usable_h = (h - 2.0 * margin_y).max(6.0);

    for (slot, &idx) in unplaced_indices.iter().enumerate() {
        let r = slot / cols;
        let c = slot % cols;
        let fx = if cols > 1 {
            c as f64 / (cols - 1) as f64
        } else {
            0.5
        };
        let fy = if rows > 1 {
            r as f64 / (rows - 1) as f64
        } else {
            0.5
        };
        components[idx].x_mm = ((margin_x + fx * usable_w) * 4.0).round() / 4.0;
        components[idx].y_mm = ((margin_y + fy * usable_h) * 4.0).round() / 4.0;
    }
}

struct CallArgs {
    pos: Vec<String>,
    kv: BTreeMap<String, String>,
}

fn build_component<F: Fn(&str) -> String>(
    fn_name: &str,
    args: &CallArgs,
    lhs_opt: Option<&str>,
    resolve_net: &F,
    line_no: usize,
) -> Result<Component, String> {
    let id = args
        .pos
        .first()
        .map(|s| s.trim_matches('"').trim_matches('\'').to_string())
        .or_else(|| lhs_opt.map(|s| s.to_ascii_uppercase()))
        .unwrap_or_else(|| format!("U{}", line_no));

    let (x_mm, y_mm, placed_explicit) = if let Some(at) = args.kv.get("at") {
        let (x, y) = parse_pair_mm(at)
            .ok_or_else(|| format!("line {}: invalid at={} coordinate", line_no, at))?;
        (x, y, true)
    } else {
        (0.0, 0.0, false)
    };
    let rot_deg = args
        .kv
        .get("rot")
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(0);

    let pkg_from_arg = |default_pkg: Package| -> Package {
        if let Some(p) = args.kv.get("pkg") {
            Package::parse(p)
        } else if let Some(p) = args.pos.get(1) {
            Package::parse(p)
        } else {
            default_pkg
        }
    };

    match fn_name {
        "vsource" => {
            let pos_net = resolve_net(args.kv.get("pos").map(|s| s.as_str()).unwrap_or("VCC"));
            let neg_net = resolve_net(args.kv.get("neg").map(|s| s.as_str()).unwrap_or("GND"));
            let dc = args
                .kv
                .get("dc")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(5.0);
            let ac_mag = args
                .kv
                .get("ac")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.0);
            let wave = if let Some(p) = args.kv.get("pulse") {
                let vals = parse_eng_tuple(p)?;
                if vals.len() < 4 {
                    return Err(format!(
                        "line {}: pulse=(v1, v2, period, width) needs 4 values",
                        line_no
                    ));
                }
                Waveform::Pulse {
                    v1: vals[0],
                    v2: vals[1],
                    period: vals[2],
                    width: vals[3],
                }
            } else if let Some(s) = args.kv.get("sine") {
                let vals = parse_eng_tuple(s)?;
                if vals.len() < 3 {
                    return Err(format!(
                        "line {}: sine=(offset, amp, freq) needs 3 values",
                        line_no
                    ));
                }
                Waveform::Sine {
                    offset: vals[0],
                    amp: vals[1],
                    freq: vals[2],
                }
            } else {
                Waveform::Dc(dc)
            };
            let pkg = if placed_explicit {
                pkg_from_arg(Package::Hdr2)
            } else {
                Package::Virtual
            };
            Ok(Component {
                id,
                kind: CompKind::VSource { dc, wave, ac_mag },
                package: pkg,
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![pos_net, neg_net],
                value_label: format!("{:.2}V", dc),
            })
        }
        "isource" => {
            let pos_net = resolve_net(args.kv.get("pos").map(|s| s.as_str()).unwrap_or("IN"));
            let neg_net = resolve_net(args.kv.get("neg").map(|s| s.as_str()).unwrap_or("GND"));
            let dc = args
                .kv
                .get("dc")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(1e-3);
            Ok(Component {
                id,
                kind: CompKind::ISource { dc },
                package: Package::Virtual,
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![pos_net, neg_net],
                value_label: format_eng(dc, "A"),
            })
        }
        "resistor" => {
            let ohms = parse_eng_value(
                args.kv
                    .get("val")
                    .or_else(|| args.kv.get("r"))
                    .map(|s| s.as_str())
                    .unwrap_or("1k"),
            )?;
            let a = resolve_net(args.kv.get("a").map(|s| s.as_str()).unwrap_or("N1"));
            let b = resolve_net(args.kv.get("b").map(|s| s.as_str()).unwrap_or("GND"));
            Ok(Component {
                id,
                kind: CompKind::Resistor { ohms },
                package: pkg_from_arg(Package::Smd0603),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![a, b],
                value_label: format_eng(ohms, "R"),
            })
        }
        "capacitor" => {
            let farads = parse_eng_value(
                args.kv
                    .get("val")
                    .or_else(|| args.kv.get("c"))
                    .map(|s| s.as_str())
                    .unwrap_or("100n"),
            )?;
            let a = resolve_net(args.kv.get("a").map(|s| s.as_str()).unwrap_or("N1"));
            let b = resolve_net(args.kv.get("b").map(|s| s.as_str()).unwrap_or("GND"));
            Ok(Component {
                id,
                kind: CompKind::Capacitor { farads },
                package: pkg_from_arg(Package::Smd0603),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![a, b],
                value_label: format_eng(farads, "F"),
            })
        }
        "inductor" => {
            let henries = parse_eng_value(
                args.kv
                    .get("val")
                    .or_else(|| args.kv.get("l"))
                    .map(|s| s.as_str())
                    .unwrap_or("10u"),
            )?;
            let a = resolve_net(args.kv.get("a").map(|s| s.as_str()).unwrap_or("N1"));
            let b = resolve_net(args.kv.get("b").map(|s| s.as_str()).unwrap_or("N2"));
            Ok(Component {
                id,
                kind: CompKind::Inductor { henries },
                package: pkg_from_arg(Package::Smd1206),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![a, b],
                value_label: format_eng(henries, "H"),
            })
        }
        "diode" => {
            let a = resolve_net(
                args.kv
                    .get("a")
                    .or_else(|| args.kv.get("anode"))
                    .map(|s| s.as_str())
                    .unwrap_or("N1"),
            );
            let k = resolve_net(
                args.kv
                    .get("k")
                    .or_else(|| args.kv.get("cathode"))
                    .or_else(|| args.kv.get("b"))
                    .map(|s| s.as_str())
                    .unwrap_or("GND"),
            );
            let vf_nom = args
                .kv
                .get("vf")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.7);
            let n_ideal = args
                .kv
                .get("n")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.5);
            let is_sat = args
                .kv
                .get("is")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or_else(|| is_from_vf(vf_nom, n_ideal, 0.010));
            Ok(Component {
                id,
                kind: CompKind::Diode {
                    is_sat,
                    n_ideal,
                    vf_nom,
                },
                package: pkg_from_arg(Package::Smd0805),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![a, k],
                value_label: format!("Vf={:.1}V", vf_nom),
            })
        }
        "zener" => {
            let a = resolve_net(
                args.kv
                    .get("a")
                    .or_else(|| args.kv.get("anode"))
                    .map(|s| s.as_str())
                    .unwrap_or("GND"),
            );
            let k = resolve_net(
                args.kv
                    .get("k")
                    .or_else(|| args.kv.get("cathode"))
                    .or_else(|| args.kv.get("b"))
                    .map(|s| s.as_str())
                    .unwrap_or("VREG"),
            );
            let vz = args
                .kv
                .get("vz")
                .or_else(|| args.kv.get("val"))
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(5.1);
            let vf_nom = args
                .kv
                .get("vf")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.7);
            let n_ideal = 1.5;
            let is_sat = is_from_vf(vf_nom, n_ideal, 0.010);
            Ok(Component {
                id,
                kind: CompKind::Zener {
                    vz,
                    is_sat,
                    n_ideal,
                    vf_nom,
                },
                package: pkg_from_arg(Package::Smd0805),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![a, k],
                value_label: format!("Vz={:.1}V", vz),
            })
        }
        "npn" | "bjt_npn" => {
            // SOT-23 pinout: 1=Base, 2=Emitter, 3=Collector
            let b_net = resolve_net(args.kv.get("b").map(|s| s.as_str()).unwrap_or("BASE"));
            let e_net = resolve_net(args.kv.get("e").map(|s| s.as_str()).unwrap_or("GND"));
            let c_net = resolve_net(args.kv.get("c").map(|s| s.as_str()).unwrap_or("VCC"));
            let beta = args
                .kv
                .get("beta")
                .or_else(|| args.kv.get("hfe"))
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(150.0)
                .clamp(10.0, 600.0);
            let vbe_on = args
                .kv
                .get("vbe")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.68);
            let vce_sat = args
                .kv
                .get("vce_sat")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.20);
            Ok(Component {
                id,
                kind: CompKind::BjtNpn {
                    beta,
                    vbe_on,
                    vce_sat,
                },
                package: pkg_from_arg(Package::Sot23),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![b_net, e_net, c_net],
                value_label: format!("NPN hFE={:.0}", beta),
            })
        }
        "led" => {
            let a = resolve_net(
                args.kv
                    .get("a")
                    .or_else(|| args.kv.get("anode"))
                    .map(|s| s.as_str())
                    .unwrap_or("N_LED"),
            );
            let k = resolve_net(
                args.kv
                    .get("k")
                    .or_else(|| args.kv.get("cathode"))
                    .or_else(|| args.kv.get("b"))
                    .map(|s| s.as_str())
                    .unwrap_or("GND"),
            );
            let color = args
                .kv
                .get("color")
                .map(|s| LedColor::parse(s))
                .unwrap_or(LedColor::Emerald);
            let vf_nom = args
                .kv
                .get("vf")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(match color {
                    LedColor::Red | LedColor::Amber => 2.0,
                    LedColor::Emerald => 2.2,
                    LedColor::Blue | LedColor::White => 3.0,
                });
            let n_ideal = 2.0;
            let is_sat = is_from_vf(vf_nom, n_ideal, 0.010);
            Ok(Component {
                id,
                kind: CompKind::Led {
                    color,
                    is_sat,
                    n_ideal,
                    vf_nom,
                },
                package: pkg_from_arg(Package::Smd0603),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins: vec![a, k],
                value_label: format!("LED {:.1}V", vf_nom),
            })
        }
        "ldo" => {
            let vout_target = args
                .kv
                .get("vout_target")
                .or_else(|| args.kv.get("val"))
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(3.3);
            let dropout = args
                .kv
                .get("dropout")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.35);
            let vin = resolve_net(args.kv.get("vin").map(|s| s.as_str()).unwrap_or("VBUS"));
            let vout = resolve_net(args.kv.get("vout").map(|s| s.as_str()).unwrap_or("VOUT"));
            let gnd = resolve_net(args.kv.get("gnd").map(|s| s.as_str()).unwrap_or("GND"));
            Ok(Component {
                id,
                kind: CompKind::Ldo {
                    vout_target,
                    dropout,
                },
                package: pkg_from_arg(Package::Sot223),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                // SOT-223 pinout: 1=GND, 2=VOUT, 3=VIN, 4=VOUT(tab)
                pins: vec![gnd, vout.clone(), vin, vout],
                value_label: format!("LDO {:.1}V", vout_target),
            })
        }
        "opamp" => {
            let gain = args
                .kv
                .get("gain")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(1e5);
            let inp = resolve_net(args.kv.get("inp").map(|s| s.as_str()).unwrap_or("INP"));
            let inn = resolve_net(args.kv.get("inn").map(|s| s.as_str()).unwrap_or("INN"));
            let out = resolve_net(args.kv.get("out").map(|s| s.as_str()).unwrap_or("OUT"));
            let vcc = resolve_net(args.kv.get("vcc").map(|s| s.as_str()).unwrap_or("VCC"));
            let vee = resolve_net(args.kv.get("vee").map(|s| s.as_str()).unwrap_or("GND"));
            Ok(Component {
                id,
                kind: CompKind::OpAmp { gain },
                package: pkg_from_arg(Package::Soic8),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                // SOIC-8 standard opamp pinout: 1=OUT, 2=INN, 3=INP, 4=VEE, 8=VCC
                pins: vec![
                    out,
                    inn,
                    inp,
                    vee,
                    String::new(),
                    String::new(),
                    String::new(),
                    vcc,
                ],
                value_label: "OPAMP".to_string(),
            })
        }
        "mosfet_n" | "nmos" => {
            let vth = args
                .kv
                .get("vth")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(1.5);
            let kp = args
                .kv
                .get("kp")
                .and_then(|v| parse_eng_value(v).ok())
                .unwrap_or(0.5);
            let d = resolve_net(args.kv.get("d").map(|s| s.as_str()).unwrap_or("DRAIN"));
            let g = resolve_net(args.kv.get("g").map(|s| s.as_str()).unwrap_or("GATE"));
            let s = resolve_net(args.kv.get("s").map(|s| s.as_str()).unwrap_or("GND"));
            Ok(Component {
                id,
                kind: CompKind::MosfetN { vth, kp },
                package: pkg_from_arg(Package::Sot23),
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                // SOT-23 NMOS pinout: 1=Gate, 2=Source, 3=Drain
                pins: vec![g, s, d],
                value_label: format!("NMOS Vth={:.1}V", vth),
            })
        }
        "connector" | "usb_c" | "header" => {
            let default_pkg = if fn_name == "usb_c" {
                Package::UsbC
            } else {
                Package::Hdr4
            };
            let pkg = pkg_from_arg(default_pkg);
            let mut pins = Vec::new();
            if let Some(raw_pins) = args.kv.get("pins") {
                let inner = raw_pins
                    .trim()
                    .trim_start_matches('[')
                    .trim_end_matches(']');
                for item in inner.split(',') {
                    let t = item.trim();
                    if !t.is_empty() {
                        pins.push(resolve_net(t));
                    }
                }
            } else {
                let vbus = resolve_net(args.kv.get("vbus").map(|s| s.as_str()).unwrap_or("VBUS"));
                let gnd = resolve_net(args.kv.get("gnd").map(|s| s.as_str()).unwrap_or("GND"));
                pins.push(vbus);
                pins.push(gnd);
            }
            Ok(Component {
                id,
                kind: CompKind::Connector,
                package: pkg,
                x_mm,
                y_mm,
                rot_deg,
                placed_explicit,
                pins,
                value_label: pkg.as_str().to_string(),
            })
        }
        other => Err(format!("line {}: unknown component '{}'", line_no, other)),
    }
}

/// Compute Shockley saturation current `Is` that yields `i_nom` at forward voltage `vf_nom`.
pub fn is_from_vf(vf_nom: f64, n_ideal: f64, i_nom: f64) -> f64 {
    let vt = 0.02585;
    let exp_arg = (vf_nom / (n_ideal * vt)).min(60.0);
    (i_nom / exp_arg.exp()).max(1e-24)
}

/// Translate a standard SPICE `.cir` netlist (including `.subckt` / `X` macro expansion)
/// into a declarative `.kirc` board specification.
pub fn import_spice_cir(src: &str) -> Result<String, String> {
    let mut name = "imported_spice".to_string();
    let mut subckts: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut top_lines: Vec<String> = Vec::new();

    // Pass 1: extract `.subckt <name> <ports...> ... .ends` definitions and top-level statements.
    let mut active_sub: Option<(String, Vec<String>, Vec<String>)> = None;
    for (idx, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if idx == 0 && line.starts_with('*') {
            let candidate: String = line
                .trim_start_matches('*')
                .trim()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            if !candidate.is_empty() {
                name = candidate.trim_matches('_').to_ascii_lowercase();
            }
            continue;
        }
        if line.starts_with('*') || line.starts_with(';') {
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low.starts_with(".subckt ") {
            let toks: Vec<&str> = line.split_whitespace().collect();
            if toks.len() >= 3 {
                let sname = toks[1].to_ascii_lowercase();
                let ports = toks[2..].iter().map(|s| s.to_string()).collect();
                active_sub = Some((sname, ports, Vec::new()));
            }
            continue;
        }
        if low.starts_with(".ends") {
            if let Some((sname, ports, body)) = active_sub.take() {
                subckts.insert(sname, (ports, body));
            }
            continue;
        }
        if let Some((_, _, ref mut body)) = active_sub {
            body.push(line.to_string());
        } else {
            top_lines.push(line.to_string());
        }
    }

    // Pass 2: expand `X<id> <nodes...> <subckt>` instances into flat SPICE lines.
    let mut flat_lines: Vec<String> = Vec::new();
    for line in &top_lines {
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.len() >= 3 && toks[0].to_ascii_uppercase().starts_with('X') {
            let inst = toks[0];
            let sname = toks[toks.len() - 1].to_ascii_lowercase();
            let actual_nodes = &toks[1..toks.len() - 1];
            if let Some((ports, body)) = subckts.get(&sname) {
                let mut port_map: BTreeMap<String, String> = BTreeMap::new();
                for (p, a) in ports.iter().zip(actual_nodes.iter()) {
                    port_map.insert(p.to_ascii_lowercase(), (*a).to_string());
                }
                for bline in body {
                    let btoks: Vec<&str> = bline.split_whitespace().collect();
                    if btoks.len() < 4 {
                        continue;
                    }
                    let dev = format!("{}_{}", btoks[0], inst);
                    let map_node = |n: &str| -> String {
                        if let Some(m) = port_map.get(&n.to_ascii_lowercase()) {
                            m.clone()
                        } else if n == "0" || n.eq_ignore_ascii_case("gnd") {
                            "0".to_string()
                        } else {
                            format!("{}_{}", inst, n)
                        }
                    };
                    let n1 = map_node(btoks[1]);
                    let n2 = map_node(btoks[2]);
                    let rest = btoks[3..].join(" ");
                    flat_lines.push(format!("{} {} {} {}", dev, n1, n2, rest));
                }
                continue;
            }
        }
        flat_lines.push(line.clone());
    }

    let mut lines_out: Vec<String> = Vec::new();
    for line in &flat_lines {
        let low = line.to_ascii_lowercase();
        if low.starts_with(".end") || low.starts_with(".op") {
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        if low.starts_with(".tran") && toks.len() >= 3 {
            lines_out.push(format!("  sim tran(dt={}, stop={})", toks[1], toks[2]));
            continue;
        }
        if low.starts_with(".ac") && toks.len() >= 5 {
            lines_out.push(format!(
                "  sim ac(start={}, stop={}, points=60)",
                toks[3], toks[4]
            ));
            continue;
        }
        if toks.len() < 4 {
            continue;
        }
        let dev = toks[0];
        let n1 = normalize_net(toks[1]);
        let n2 = normalize_net(toks[2]);
        let val = toks[3];
        let prefix = dev.chars().next().unwrap_or(' ').to_ascii_uppercase();
        match prefix {
            'V' => {
                let mut ac_str = String::new();
                for w in toks.windows(2) {
                    if w[0].eq_ignore_ascii_case("ac") {
                        ac_str = format!(", ac={}", w[1]);
                    }
                }
                let dc_val = if val.eq_ignore_ascii_case("dc") && toks.len() >= 5 {
                    toks[4]
                } else {
                    val
                };
                lines_out.push(format!(
                    "  vsource(\"{}\", pos={}, neg={}, dc={}{})",
                    dev, n1, n2, dc_val, ac_str
                ));
            }
            'I' => {
                lines_out.push(format!(
                    "  isource(\"{}\", pos={}, neg={}, dc={})",
                    dev, n1, n2, val
                ));
            }
            'R' => {
                lines_out.push(format!(
                    "  resistor(\"{}\", 0603, val={}, a={}, b={})",
                    dev, val, n1, n2
                ));
            }
            'C' => {
                lines_out.push(format!(
                    "  capacitor(\"{}\", 0603, val={}, a={}, b={})",
                    dev, val, n1, n2
                ));
            }
            'L' => {
                lines_out.push(format!(
                    "  inductor(\"{}\", 1206, val={}, a={}, b={})",
                    dev, val, n1, n2
                ));
            }
            'D' => {
                lines_out.push(format!("  diode(\"{}\", 0805, a={}, k={})", dev, n1, n2));
            }
            _ => {}
        }
    }

    if lines_out.is_empty() {
        return Err("SPICE netlist contained no recognized devices (V/I/R/C/L/D)".to_string());
    }

    let mut out = format!(
        "board \"{}\" size=(44mm, 28mm) layers=2 mask=emerald {{\n",
        name
    );
    for l in lines_out {
        out.push_str(&l);
        out.push('\n');
    }
    out.push_str("  assert drc_errors() == 0\n}\n");
    Ok(out)
}

fn strip_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            in_str = !in_str;
        } else if !in_str
            && (bytes[i] == b'#' || (bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/')))
        {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn strip_call<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(name)?.trim_start();
    let rest = rest.strip_prefix('(')?;
    rest.strip_suffix(')')
}

fn split_top_level_eq(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' => in_str = !in_str,
            b'(' | b'[' if !in_str => depth += 1,
            b')' | b']' if !in_str => depth = depth.saturating_sub(1),
            b'=' if !in_str && depth == 0 => {
                let prev = if i > 0 { bytes[i - 1] } else { 0 };
                let next = bytes.get(i + 1).copied().unwrap_or(0);
                if !matches!(prev, b'!' | b'<' | b'>' | b'=') && next != b'=' {
                    return Some((&s[..i], &s[i + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn split_assert_message(s: &str) -> (String, String) {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' => in_str = !in_str,
            b'(' | b'[' if !in_str => depth += 1,
            b')' | b']' if !in_str => depth = depth.saturating_sub(1),
            b',' if !in_str && depth == 0 => {
                let expr = s[..i].trim().to_string();
                let msg = s[i + 1..].trim().trim_matches('"').to_string();
                return (expr, msg);
            }
            _ => {}
        }
    }
    (s.trim().to_string(), s.trim().to_string())
}

fn parse_header_attrs(hdr: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let bytes = hdr.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            i += 1;
            continue;
        }
        if bytes[i].is_ascii_alphabetic() {
            let ks = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let key = &hdr[ks..i];
            if i < bytes.len() && bytes[i] == b'=' {
                i += 1;
                let vs = i;
                let mut depth = 0usize;
                while i < bytes.len() {
                    match bytes[i] {
                        b'(' => depth += 1,
                        b')' => depth = depth.saturating_sub(1),
                        b' ' | b'\t' if depth == 0 => break,
                        _ => {}
                    }
                    i += 1;
                }
                map.insert(key.to_ascii_lowercase(), hdr[vs..i].trim().to_string());
                continue;
            }
        }
        i += 1;
    }
    map
}

fn parse_call_args(inner: &str) -> CallArgs {
    let mut pos = Vec::new();
    let mut kv = BTreeMap::new();
    for item in split_top_level_commas(inner) {
        if let Some((k, v)) = split_top_level_eq(&item) {
            kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        } else if !item.trim().is_empty() {
            pos.push(item.trim().to_string());
        }
    }
    CallArgs { pos, kv }
}

fn split_top_level_commas(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut start = 0usize;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' => in_str = !in_str,
            b'(' | b'[' if !in_str => depth += 1,
            b')' | b']' if !in_str => depth = depth.saturating_sub(1),
            b',' if !in_str && depth == 0 => {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn parse_pair_mm(s: &str) -> Option<(f64, f64)> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 2 {
        return None;
    }
    let a = parse_eng_value(parts[0]).ok()?;
    let b = parse_eng_value(parts[1]).ok()?;
    Some((a, b))
}

fn parse_eng_tuple(s: &str) -> Result<Vec<f64>, String> {
    let inner = s.trim().trim_start_matches('(').trim_end_matches(')');
    let mut out = Vec::new();
    for p in inner.split(',') {
        out.push(parse_eng_value(p)?);
    }
    Ok(out)
}
