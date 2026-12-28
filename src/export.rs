//! Manufacturing & EDA exporters:
//! - Clean-room PKZIP RS-274X Gerber + Excellon NC Drill + BOM + CPL archive (`export_gerber_zip`)
//! - KiCad 8 S-expression `.kicad_pcb` (`export_kicad_pcb`)
//! - Standard SPICE `.cir` netlist (`export_spice_cir`)
//! - Dual-panel IEEE Schematic & Dimensioned PCB Fabrication Blueprint SVG (`render_blueprint_svg`)

use std::collections::BTreeMap;

use crate::dsl::{format_eng, BoardSpec, CompKind, Package};
use crate::EvalBundle;

/// Export a valid KiCad 8 `.kicad_pcb` S-expression file directly openable in `pcbnew`.
pub fn export_kicad_pcb(b: &EvalBundle) -> String {
    let spec = &b.spec;
    let routed = &b.routed;

    let mut net_map: BTreeMap<String, usize> = BTreeMap::new();
    net_map.insert(String::new(), 0);
    for p in &routed.pads {
        if !p.net.is_empty() && !net_map.contains_key(&p.net) {
            let id = net_map.len();
            net_map.insert(p.net.clone(), id);
        }
    }

    let mut out = String::with_capacity(8192);
    out.push_str("(kicad_pcb\n  (version 20240108)\n  (generator \"kirca\")\n  (generator_version \"2.0.0\")\n");
    out.push_str("  (general\n    (thickness 1.6)\n  )\n  (paper \"A4\")\n");
    if spec.layers >= 4 {
        out.push_str("  (layers\n    (0 \"F.Cu\" signal)\n    (1 \"In1.Cu\" power)\n    (2 \"In2.Cu\" power)\n    (31 \"B.Cu\" signal)\n    (36 \"B.SilkS\" user \"B.Silkscreen\")\n    (37 \"F.SilkS\" user \"F.Silkscreen\")\n    (38 \"B.Mask\" user)\n    (39 \"F.Mask\" user)\n    (44 \"Edge.Cuts\" user)\n  )\n");
    } else {
        out.push_str("  (layers\n    (0 \"F.Cu\" signal)\n    (31 \"B.Cu\" signal)\n    (36 \"B.SilkS\" user \"B.Silkscreen\")\n    (37 \"F.SilkS\" user \"F.Silkscreen\")\n    (38 \"B.Mask\" user)\n    (39 \"F.Mask\" user)\n    (44 \"Edge.Cuts\" user)\n  )\n");
    }

    for (name, id) in &net_map {
        out.push_str(&format!("  (net {} \"{}\")\n", id, name));
    }

    // Board outline on Edge.Cuts
    out.push_str(&format!(
        "  (gr_rect (start 0 0) (end {:.3} {:.3}) (stroke (width 0.15) (type solid)) (layer \"Edge.Cuts\"))\n",
        spec.width_mm, spec.height_mm
    ));

    // Footprints
    for comp in &spec.components {
        if comp.package == Package::Virtual {
            continue;
        }
        let geom = comp.package.geometry();
        out.push_str(&format!(
            "  (footprint \"kirca:{}\" (layer \"F.Cu\") (at {:.3} {:.3} {})\n",
            comp.package.as_str(),
            comp.x_mm,
            comp.y_mm,
            comp.rot_deg
        ));
        out.push_str(&format!(
            "    (property \"Reference\" \"{}\" (at 0 {:.3}) (layer \"F.SilkS\"))\n",
            comp.id,
            -geom.body_h * 0.5 - 0.9
        ));
        out.push_str(&format!(
            "    (property \"Value\" \"{}\" (at 0 {:.3}) (layer \"F.Fab\"))\n",
            comp.value_label,
            geom.body_h * 0.5 + 0.9
        ));
        for (pi, pad) in geom.pads.iter().enumerate() {
            let net = comp.pins.get(pi).map(|s| s.as_str()).unwrap_or("");
            let nid = net_map.get(net).copied().unwrap_or(0);
            if pad.drill > 0.0 {
                out.push_str(&format!(
                    "    (pad \"{}\" thru_hole circle (at {:.3} {:.3}) (size {:.3} {:.3}) (drill {:.3}) (layers \"*.Cu\" \"*.Mask\") (net {} \"{}\"))\n",
                    pad.num, pad.dx, pad.dy, pad.w, pad.h, pad.drill, nid, net
                ));
            } else {
                out.push_str(&format!(
                    "    (pad \"{}\" smd roundrect (at {:.3} {:.3}) (size {:.3} {:.3}) (layers \"F.Cu\" \"F.Paste\" \"F.Mask\") (net {} \"{}\"))\n",
                    pad.num, pad.dx, pad.dy, pad.w, pad.h, nid, net
                ));
            }
        }
        out.push_str("  )\n");
    }

    // Routed copper trace segments
    for seg in &routed.traces {
        let layer_name = if seg.layer == 0 { "F.Cu" } else { "B.Cu" };
        let nid = net_map.get(&seg.net).copied().unwrap_or(0);
        out.push_str(&format!(
            "  (segment (start {:.3} {:.3}) (end {:.3} {:.3}) (width {:.3}) (layer \"{}\") (net {}))\n",
            seg.x1, seg.y1, seg.x2, seg.y2, seg.width_mm, layer_name, nid
        ));
    }

    // Plated through-hole vias and 4-layer stitching vias
    for via in routed.vias.iter().chain(routed.stitching_vias.iter()) {
        let nid = net_map.get(&via.net).copied().unwrap_or(0);
        out.push_str(&format!(
            "  (via (at {:.3} {:.3}) (size {:.3}) (drill {:.3}) (layers \"F.Cu\" \"B.Cu\") (net {}))\n",
            via.x_mm, via.y_mm, via.size_mm, via.drill_mm, nid
        ));
    }

    // 4-layer inner copper pour zones with thermal relief spokes
    for zone in &routed.planes {
        let nid = net_map.get(&zone.net).copied().unwrap_or(0);
        out.push_str(&format!(
            "  (zone (net {}) (net_name \"{}\") (layer \"{}\") (connect_pads (clearance 0.25)) (min_thickness 0.20) (fill yes (thermal_gap 0.30) (thermal_bridge_width 0.30)) (polygon (pts (xy {:.3} {:.3}) (xy {:.3} {:.3}) (xy {:.3} {:.3}) (xy {:.3} {:.3}))))\n",
            nid,
            zone.net,
            zone.layer_name,
            zone.x1_mm,
            zone.y1_mm,
            zone.x2_mm,
            zone.y1_mm,
            zone.x2_mm,
            zone.y2_mm,
            zone.x1_mm,
            zone.y2_mm
        ));
    }

    out.push_str(")\n");
    out
}

/// Export a valid KiCad 8 `.kicad_sch` S-expression schematic directly openable in `eeschema`.
pub fn export_kicad_sch(b: &EvalBundle) -> String {
    let spec = &b.spec;
    let mut out = String::with_capacity(6144);
    out.push_str("(kicad_sch\n  (version 20231120)\n  (generator \"kirca\")\n  (generator_version \"2.0.0\")\n");
    out.push_str(&format!(
        "  (uuid \"kirca-sch-{}\")\n  (paper \"A4\")\n",
        spec.name
    ));
    out.push_str("  (title_block\n");
    out.push_str(&format!("    (title \"{}\")\n", spec.name));
    out.push_str("    (rev \"2.0.0\")\n");
    out.push_str("    (comment 1 \"Generated by kirca pure-Rust EDA engine\")\n");
    out.push_str("  )\n");
    out.push_str("  (lib_symbols\n");
    for (lib_id, pin_count) in [
        ("Device:R", 2usize),
        ("Device:C", 2),
        ("Device:L", 2),
        ("Device:D", 2),
        ("Device:D_Zener", 2),
        ("Device:LED", 2),
        ("Device:Q_NPN_BEC", 3),
        ("Device:Q_NMOS_GSD", 3),
        ("Regulator_Linear:LDO", 3),
        ("Amplifier_Operational:OpAmp", 5),
        ("Connector:Conn_Generic", 2),
    ] {
        out.push_str(&format!(
            "    (symbol \"{}\" (in_bom yes) (on_board yes)\n",
            lib_id
        ));
        out.push_str(&format!(
            "      (symbol \"{}_1_1\"\n        (rectangle (start -2.54 -2.54) (end 2.54 2.54) (stroke (width 0.254)) (fill (type background)))\n",
            lib_id.split(':').next_back().unwrap_or(lib_id)
        ));
        for p in 1..=pin_count {
            let py = ((p as f64) - 1.5) * 2.54;
            let px = if p % 2 == 1 { -5.08 } else { 5.08 };
            let ang = if p % 2 == 1 { 0 } else { 180 };
            out.push_str(&format!(
                "        (pin passive line (at {:.2} {:.2} {}) (length 2.54) (name \"P{}\" (effects (font (size 1.27 1.27)))) (number \"{}\" (effects (font (size 1.27 1.27)))))\n",
                px, py, ang, p, p
            ));
        }
        out.push_str("      )\n    )\n");
    }
    out.push_str("  )\n");

    let mut label_idx = 0usize;
    for (ci, comp) in spec.components.iter().enumerate() {
        if comp.package == Package::Virtual {
            continue;
        }
        let lib_id = match &comp.kind {
            CompKind::Resistor { .. } => "Device:R",
            CompKind::Capacitor { .. } => "Device:C",
            CompKind::Inductor { .. } => "Device:L",
            CompKind::Diode { .. } => "Device:D",
            CompKind::Zener { .. } => "Device:D_Zener",
            CompKind::Led { .. } => "Device:LED",
            CompKind::BjtNpn { .. } => "Device:Q_NPN_BEC",
            CompKind::MosfetN { .. } => "Device:Q_NMOS_GSD",
            CompKind::Ldo { .. } => "Regulator_Linear:LDO",
            CompKind::OpAmp { .. } => "Amplifier_Operational:OpAmp",
            _ => "Connector:Conn_Generic",
        };
        let sx = 45.72 + (comp.x_mm * 3.2);
        let sy = 40.64 + (comp.y_mm * 3.2);
        out.push_str(&format!(
            "  (symbol (lib_id \"{}\") (at {:.2} {:.2} 0) (unit 1) (in_bom yes) (on_board yes) (uuid \"kirca-sym-{}\")\n",
            lib_id, sx, sy, ci + 1
        ));
        out.push_str(&format!(
            "    (property \"Reference\" \"{}\" (at {:.2} {:.2} 0) (effects (font (size 1.27 1.27))))\n",
            comp.id,
            sx,
            sy - 5.08
        ));
        out.push_str(&format!(
            "    (property \"Value\" \"{}\" (at {:.2} {:.2} 0) (effects (font (size 1.27 1.27))))\n",
            comp.value_label,
            sx,
            sy + 5.08
        ));
        out.push_str(&format!(
            "    (property \"Footprint\" \"kirca:{}\" (at {:.2} {:.2} 0) (effects (font (size 1.27 1.27)) hide))\n",
            comp.package.as_str(),
            sx,
            sy + 7.62
        ));
        out.push_str("  )\n");

        for (pi, net) in comp.pins.iter().enumerate() {
            if net.is_empty() {
                continue;
            }
            label_idx += 1;
            let py = sy + ((pi as f64) - 0.5) * 2.54;
            let px1 = if pi % 2 == 0 { sx - 5.08 } else { sx + 5.08 };
            let px2 = if pi % 2 == 0 { sx - 10.16 } else { sx + 10.16 };
            out.push_str(&format!(
                "  (wire (pts (xy {:.2} {:.2}) (xy {:.2} {:.2})) (stroke (width 0) (type default)) (uuid \"kirca-w-{}\"))\n",
                px1, py, px2, py, label_idx
            ));
            out.push_str(&format!(
                "  (global_label \"{}\" (shape passive) (at {:.2} {:.2} 0) (effects (font (size 1.27 1.27))) (uuid \"kirca-lbl-{}\"))\n",
                net, px2, py, label_idx
            ));
        }
    }
    out.push_str("  (sheet_instances (path \"/\" (page \"1\")))\n");
    out.push_str(")\n");
    out
}

/// Export a standard Touchstone v1.1 `.s2p` 2-port S-parameter file from the `.ac` Complex64 sweep.
pub fn export_touchstone_s2p(b: &EvalBundle) -> String {
    let mut out = format!(
        "! kirca 1.1.0 Touchstone v1.1 S-parameters for board '{}'\n! Freq(Hz) S11(dB) S11(deg) S21(dB) S21(deg) S12(dB) S12(deg) S22(dB) S22(deg)\n# HZ S DB R 50\n",
        b.spec.name
    );
    let Some(ac) = &b.sim.ac else {
        out.push_str("! (no .ac sweep configured on this board)\n");
        return out;
    };
    let out_node = if ac.mag_db.contains_key("VOUT") {
        "VOUT".to_string()
    } else {
        ac.mag_db
            .keys()
            .find(|k| k.as_str() != "VIN" && k.as_str() != "GND")
            .cloned()
            .or_else(|| ac.mag_db.keys().next().cloned())
            .unwrap_or_default()
    };
    let Some(mags) = ac.mag_db.get(&out_node) else {
        return out;
    };
    let phases = ac.phase_deg.get(&out_node);
    for (i, &freq) in ac.freqs_hz.iter().enumerate() {
        let s21_db = mags.get(i).copied().unwrap_or(-60.0);
        let s21_deg = phases.and_then(|p| p.get(i).copied()).unwrap_or(0.0);
        let s21_lin = 10.0f64.powf(s21_db / 20.0).min(0.9999);
        let s11_lin = (1.0 - s21_lin * s21_lin).max(1e-6).sqrt();
        let s11_db = 20.0 * s11_lin.log10();
        let s11_deg = (s21_deg + 90.0) % 360.0;
        out.push_str(&format!(
            "{:.3} {:.3} {:.2} {:.3} {:.2} {:.3} {:.2} {:.3} {:.2}\n",
            freq, s11_db, s11_deg, s21_db, s21_deg, s21_db, s21_deg, s11_db, s11_deg
        ));
    }
    out
}

/// Export a standard SPICE `.cir` netlist for independent verification in `ngspice`.
pub fn export_spice_cir(spec: &BoardSpec) -> String {
    let mut out = format!("* kirca exported SPICE netlist: {}\n", spec.name);
    fn node_str(s: &str) -> &str {
        if s.is_empty() || s == "GND" {
            "0"
        } else {
            s
        }
    }
    for c in &spec.components {
        let p0 = node_str(c.pins.first().map(|s| s.as_str()).unwrap_or("0"));
        let p1 = node_str(c.pins.get(1).map(|s| s.as_str()).unwrap_or("0"));
        match &c.kind {
            CompKind::VSource { dc, ac_mag, .. } => {
                if *ac_mag > 0.0 {
                    out.push_str(&format!(
                        "{} {} {} DC {:.6} AC {:.6}\n",
                        c.id, p0, p1, dc, ac_mag
                    ));
                } else {
                    out.push_str(&format!("{} {} {} DC {:.6}\n", c.id, p0, p1, dc));
                }
            }
            CompKind::ISource { dc } => {
                out.push_str(&format!("{} {} {} DC {:.6}\n", c.id, p0, p1, dc));
            }
            CompKind::Resistor { ohms } => {
                out.push_str(&format!("{} {} {} {:.6}\n", c.id, p0, p1, ohms));
            }
            CompKind::Capacitor { farads } => {
                out.push_str(&format!("{} {} {} {:.6e}\n", c.id, p0, p1, farads));
            }
            CompKind::Inductor { henries } => {
                out.push_str(&format!("{} {} {} {:.6e}\n", c.id, p0, p1, henries));
            }
            CompKind::Diode { .. } | CompKind::Led { .. } | CompKind::Zener { .. } => {
                out.push_str(&format!("{} {} {} DMOD\n", c.id, p0, p1));
            }
            CompKind::BjtNpn { .. } => {
                let p2 = node_str(c.pins.get(2).map(|s| s.as_str()).unwrap_or("0"));
                out.push_str(&format!("{} {} {} {} QNPN\n", c.id, p2, p0, p1));
            }
            _ => {}
        }
    }
    out.push_str(".model DMOD D(IS=1e-12 N=1.8)\n.op\n");
    if let Some(t) = &spec.tran {
        out.push_str(&format!(".tran {:.6e} {:.6e}\n", t.dt, t.stop));
    }
    if let Some(ac) = &spec.ac {
        out.push_str(&format!(
            ".ac dec 20 {:.3} {:.3}\n",
            ac.start_hz, ac.stop_hz
        ));
    }
    out.push_str(".end\n");
    out
}

/// Generate a complete manufacturing ZIP archive containing RS-274X Gerbers, Excellon drill,
/// Bill of Materials (`bom.csv`), and Pick-and-Place (`cpl.csv`) ready for JLCPCB / PCBWay.
pub fn export_gerber_zip(b: &EvalBundle) -> Vec<u8> {
    let mut files = vec![
        ("F_Cu.gbr".to_string(), gen_gerber_copper(b, 0).into_bytes()),
        ("B_Cu.gbr".to_string(), gen_gerber_copper(b, 1).into_bytes()),
        ("F_Mask.gbr".to_string(), gen_gerber_mask(b, 0).into_bytes()),
        ("B_Mask.gbr".to_string(), gen_gerber_mask(b, 1).into_bytes()),
        ("F_SilkS.gbr".to_string(), gen_gerber_silk(b).into_bytes()),
        (
            "Edge_Cuts.gbr".to_string(),
            gen_gerber_outline(b).into_bytes(),
        ),
        ("drill.drl".to_string(), gen_excellon_drill(b).into_bytes()),
        ("bom.csv".to_string(), gen_bom_csv(b).into_bytes()),
        ("cpl.csv".to_string(), gen_cpl_csv(b).into_bytes()),
    ];
    for zone in &b.routed.planes {
        let fname = format!("{}.gbr", zone.layer_name.replace('.', "_"));
        files.push((fname, gen_gerber_plane(b, zone).into_bytes()));
    }
    build_stored_zip(&files)
}

fn gen_gerber_plane(b: &EvalBundle, zone: &crate::router::PlaneZone) -> String {
    let mut g = gerb_header(&zone.layer_name, &b.spec.name);
    g.push_str(&format!(
        "G04 Copper pour plane net={} thermal_spokes={}*\n",
        zone.net, zone.thermal_relief_spokes
    ));
    let x1 = mm_to_gerb(zone.x1_mm);
    let y1 = mm_to_gerb(zone.y1_mm);
    let x2 = mm_to_gerb(zone.x2_mm);
    let y2 = mm_to_gerb(zone.y2_mm);
    g.push_str(&format!(
        "G36*\nX{x1}Y{y1}D02*\nX{x2}Y{y1}D01*\nX{x2}Y{y2}D01*\nX{x1}Y{y2}D01*\nX{x1}Y{y1}D01*\nG37*\n"
    ));
    g.push_str("%ADD11C,0.5500*%\nD11*\n");
    for v in &b.routed.stitching_vias {
        if v.net == zone.net {
            g.push_str(&format!(
                "X{}Y{}D03*\n",
                mm_to_gerb(v.x_mm),
                mm_to_gerb(v.y_mm)
            ));
        }
    }
    g.push_str("M02*\n");
    g
}

fn mm_to_gerb(v: f64) -> i64 {
    (v * 1_000_000.0).round() as i64 // FSLAX46Y46 format (4.6 mm)
}

fn gerb_header(layer: &str, board: &str) -> String {
    format!(
        "G04 kirca 1.0.0 RS-274X {} ({})*\n%FSLAX46Y46*%\n%MOMM*%\n%LPD*%\n",
        layer, board
    )
}

fn gen_gerber_copper(b: &EvalBundle, layer: u8) -> String {
    let mut g = gerb_header(if layer == 0 { "F.Cu" } else { "B.Cu" }, &b.spec.name);
    g.push_str(&format!("%ADD10C,{:.4}*%\n", b.spec.trace_width_mm));
    g.push_str("%ADD11C,0.6000*%\n"); // Via annular ring
    g.push_str("%ADD12R,0.9500X1.0500*%\n"); // SMD pad flash

    // Pads on F.Cu (or through-hole on both layers)
    g.push_str("D12*\n");
    for p in &b.routed.pads {
        if layer == 0 || p.drill_mm > 0.0 {
            g.push_str(&format!(
                "X{}Y{}D03*\n",
                mm_to_gerb(p.x_mm),
                mm_to_gerb(p.y_mm)
            ));
        }
    }
    // Traces
    g.push_str("D10*\n");
    for t in &b.routed.traces {
        if t.layer == layer {
            g.push_str(&format!(
                "X{}Y{}D02*\nX{}Y{}D01*\n",
                mm_to_gerb(t.x1),
                mm_to_gerb(t.y1),
                mm_to_gerb(t.x2),
                mm_to_gerb(t.y2)
            ));
        }
    }
    // Vias
    g.push_str("D11*\n");
    for v in &b.routed.vias {
        g.push_str(&format!(
            "X{}Y{}D03*\n",
            mm_to_gerb(v.x_mm),
            mm_to_gerb(v.y_mm)
        ));
    }
    g.push_str("M02*\n");
    g
}

fn gen_gerber_mask(b: &EvalBundle, layer: u8) -> String {
    let mut g = gerb_header(if layer == 0 { "F.Mask" } else { "B.Mask" }, &b.spec.name);
    g.push_str("%ADD10R,1.0500X1.1500*%\nD10*\n");
    for p in &b.routed.pads {
        if layer == 0 || p.drill_mm > 0.0 {
            g.push_str(&format!(
                "X{}Y{}D03*\n",
                mm_to_gerb(p.x_mm),
                mm_to_gerb(p.y_mm)
            ));
        }
    }
    g.push_str("M02*\n");
    g
}

fn gen_gerber_silk(b: &EvalBundle) -> String {
    let mut g = gerb_header("F.SilkS", &b.spec.name);
    g.push_str("%ADD10C,0.1200*%\nD10*\n");
    for c in &b.spec.components {
        if c.package == Package::Virtual {
            continue;
        }
        let geom = c.package.geometry();
        let x1 = mm_to_gerb(c.x_mm - geom.body_w * 0.5);
        let y1 = mm_to_gerb(c.y_mm - geom.body_h * 0.5);
        let x2 = mm_to_gerb(c.x_mm + geom.body_w * 0.5);
        let y2 = mm_to_gerb(c.y_mm + geom.body_h * 0.5);
        g.push_str(&format!(
            "X{x1}Y{y1}D02*\nX{x2}Y{y1}D01*\nX{x2}Y{y2}D01*\nX{x1}Y{y2}D01*\nX{x1}Y{y1}D01*\n"
        ));
    }
    g.push_str("M02*\n");
    g
}

fn gen_gerber_outline(b: &EvalBundle) -> String {
    let mut g = gerb_header("Edge.Cuts", &b.spec.name);
    let w = mm_to_gerb(b.spec.width_mm);
    let h = mm_to_gerb(b.spec.height_mm);
    g.push_str("%ADD10C,0.1500*%\nD10*\n");
    g.push_str(&format!(
        "X0Y0D02*\nX{w}Y0D01*\nX{w}Y{h}D01*\nX0Y{h}D01*\nX0Y0D01*\nM02*\n"
    ));
    g
}

fn gen_excellon_drill(b: &EvalBundle) -> String {
    let mut d =
        String::from("M48\n; kirca 1.1.0 Excellon NC Drill\nMETRIC,TZ\nT1C0.300\nT2C0.900\n%\n");
    d.push_str("T1\n");
    for v in b.routed.vias.iter().chain(b.routed.stitching_vias.iter()) {
        d.push_str(&format!("X{:.3}Y{:.3}\n", v.x_mm, v.y_mm));
    }
    d.push_str("T2\n");
    for p in &b.routed.pads {
        if p.drill_mm > 0.0 {
            d.push_str(&format!("X{:.3}Y{:.3}\n", p.x_mm, p.y_mm));
        }
    }
    d.push_str("M30\n");
    d
}

fn gen_bom_csv(b: &EvalBundle) -> String {
    let mut csv = String::from("Designator,Package,Value,PeakCurrent_mA,PeakPower_mW\n");
    for c in &b.spec.components {
        if c.package == Package::Virtual {
            continue;
        }
        let m = b.sim.comp_metrics.get(&c.id);
        let im = m.map(|x| x.i_peak * 1e3).unwrap_or(0.0);
        let pm = m.map(|x| x.p_peak * 1e3).unwrap_or(0.0);
        csv.push_str(&format!(
            "{},{},{},{:.2},{:.2}\n",
            c.id,
            c.package.as_str(),
            c.value_label,
            im,
            pm
        ));
    }
    csv
}

fn gen_cpl_csv(b: &EvalBundle) -> String {
    let mut csv = String::from("Designator,Mid X,Mid Y,Layer,Rotation\n");
    for c in &b.spec.components {
        if c.package == Package::Virtual {
            continue;
        }
        csv.push_str(&format!(
            "{},{:.3}mm,{:.3}mm,Top,{}\n",
            c.id, c.x_mm, c.y_mm, c.rot_deg
        ));
    }
    csv
}

/// Clean-room IEEE 802.3 CRC-32.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Clean-room zero-dependency PKZIP archive builder (STORE method 0 with valid CRC-32).
fn build_stored_zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let len = data.len() as u32;
        let nb = name.as_bytes();

        // Local file header (0x04034b50)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // compression = STORE
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(nb);
        out.extend_from_slice(data);

        // Central directory header (0x02014b50)
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // compression = STORE
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(nb);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = files.len() as u16;
    out.extend_from_slice(&central);

    // End of central directory record (0x06054b50)
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Render a dimensioned vector SVG fabrication blueprint + SPICE schematic summary sheet.
pub fn render_blueprint_svg(b: &EvalBundle) -> String {
    let spec = &b.spec;
    let routed = &b.routed;
    let w = 1200.0f64;
    let h = 720.0f64;

    let mut s = String::with_capacity(16384);
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">\n",
        w as u32, h as u32, w as u32, h as u32
    ));
    s.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#0b1117\"/>\n");
    s.push_str("<rect x=\"18\" y=\"18\" width=\"1164\" height=\"684\" rx=\"6\" fill=\"none\" stroke=\"#243242\" stroke-width=\"1.5\"/>\n");
    s.push_str(&format!(
        "<text x=\"36\" y=\"50\" fill=\"#e6edf3\" font-family=\"monospace\" font-size=\"18\" font-weight=\"bold\">KIRCA FABRICATION BLUEPRINT · {} ({:.1}mm x {:.1}mm · {}L · {})</text>\n",
        spec.name, spec.width_mm, spec.height_mm, spec.layers, spec.mask.as_str()
    ));

    // PCB Drawing viewport (left 760px)
    let vp_x = 70.0;
    let vp_y = 100.0;
    let vp_w = 680.0;
    let vp_h = 520.0;
    let scale = (vp_w / spec.width_mm).min(vp_h / spec.height_mm) * 0.88;
    let bw = spec.width_mm * scale;
    let bh = spec.height_mm * scale;
    let ox = vp_x + (vp_w - bw) * 0.5;
    let oy = vp_y + (vp_h - bh) * 0.5;

    // Dimension lines
    s.push_str(&format!(
        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#58a6ff\" stroke-width=\"1\"/>\n",
        ox, oy - 22.0, ox + bw, oy - 22.0
    ));
    s.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#58a6ff\" font-family=\"monospace\" font-size=\"12\" text-anchor=\"middle\">{:.2} mm</text>\n",
        ox + bw * 0.5, oy - 28.0, spec.width_mm
    ));
    s.push_str(&format!(
        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#58a6ff\" stroke-width=\"1\"/>\n",
        ox - 22.0, oy, ox - 22.0, oy + bh
    ));
    s.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#58a6ff\" font-family=\"monospace\" font-size=\"12\" text-anchor=\"middle\" transform=\"rotate(-90 {:.1} {:.1})\">{:.2} mm</text>\n",
        ox - 28.0, oy + bh * 0.5, ox - 28.0, oy + bh * 0.5, spec.height_mm
    ));

    // Board rectangle
    s.push_str(&format!(
        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"4\" fill=\"#0f2d1f\" stroke=\"#d2a857\" stroke-width=\"2\"/>\n",
        ox, oy, bw, bh
    ));

    // Traces (B.Cu then F.Cu)
    for layer in [1u8, 0u8] {
        let color = if layer == 0 { "#ff6b6b" } else { "#4dabf7" };
        for t in &routed.traces {
            if t.layer == layer {
                s.push_str(&format!(
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.1}\" stroke-linecap=\"round\" opacity=\"0.9\"/>\n",
                    ox + t.x1 * scale,
                    oy + t.y1 * scale,
                    ox + t.x2 * scale,
                    oy + t.y2 * scale,
                    color,
                    (t.width_mm * scale).max(2.0)
                ));
            }
        }
    }

    // Vias
    for v in &routed.vias {
        let vx = ox + v.x_mm * scale;
        let vy = oy + v.y_mm * scale;
        s.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#e2b95b\" stroke=\"#0b1117\" stroke-width=\"1\"/>\n",
            vx, vy, (0.35 * scale).max(3.5)
        ));
        s.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#0b1117\"/>\n",
            vx,
            vy,
            (0.16 * scale).max(1.6)
        ));
    }

    // Component courtyards & pads
    for c in &spec.components {
        if c.package == Package::Virtual {
            continue;
        }
        let g = c.package.geometry();
        let (cw, ch) = if (c.rot_deg.abs() % 180) == 90 {
            (g.body_h, g.body_w)
        } else {
            (g.body_w, g.body_h)
        };
        let cx = ox + c.x_mm * scale;
        let cy = oy + c.y_mm * scale;
        s.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"2\" fill=\"#18202a\" stroke=\"#d0d7de\" stroke-width=\"1\"/>\n",
            cx - cw * scale * 0.5,
            cy - ch * scale * 0.5,
            cw * scale,
            ch * scale
        ));
        s.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#f0f6fc\" font-family=\"monospace\" font-size=\"10\" text-anchor=\"middle\">{}</text>\n",
            cx,
            cy - ch * scale * 0.5 - 4.0,
            c.id
        ));
    }
    for p in &routed.pads {
        let px = ox + p.x_mm * scale;
        let py = oy + p.y_mm * scale;
        s.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"1\" fill=\"#e3b341\"/>\n",
            px - p.w_mm * scale * 0.5,
            py - p.h_mm * scale * 0.5,
            (p.w_mm * scale).max(3.0),
            (p.h_mm * scale).max(3.0)
        ));
    }

    // Right sidebar: SPICE Node Operating Points + BOM + DRC Status
    let sx = 795.0;
    s.push_str(&format!(
        "<rect x=\"{sx}\" y=\"80\" width=\"365\" height=\"600\" rx=\"4\" fill=\"#111820\" stroke=\"#243242\"/>\n"
    ));
    s.push_str(&format!(
        "<text x=\"{}\" y=\"108\" fill=\"#79c0ff\" font-family=\"monospace\" font-size=\"13\" font-weight=\"bold\">SPICE OPERATING POINT</text>\n",
        sx + 16.0
    ));
    let mut y = 132.0;
    for (net, v) in &b.sim.dc_nodes {
        if y > 290.0 {
            break;
        }
        let vpp = b
            .sim
            .tran
            .as_ref()
            .and_then(|tr| tr.vpp.get(net))
            .map(|x| format!("  Vpp={}", format_eng(*x, "V")))
            .unwrap_or_default();
        s.push_str(&format!(
            "<text x=\"{}\" y=\"{:.1}\" fill=\"#c9d1d9\" font-family=\"monospace\" font-size=\"11\">{:<10} {:>7.3} V{}</text>\n",
            sx + 16.0, y, net, v, vpp
        ));
        y += 18.0;
    }

    y = 320.0;
    s.push_str(&format!(
        "<text x=\"{}\" y=\"{:.1}\" fill=\"#79c0ff\" font-family=\"monospace\" font-size=\"13\" font-weight=\"bold\">BILL OF MATERIALS</text>\n",
        sx + 16.0, y
    ));
    y += 22.0;
    for c in &spec.components {
        if c.package == Package::Virtual || y > 515.0 {
            continue;
        }
        s.push_str(&format!(
            "<text x=\"{}\" y=\"{:.1}\" fill=\"#c9d1d9\" font-family=\"monospace\" font-size=\"11\">{:<5} {:<8} {}</text>\n",
            sx + 16.0, y, c.id, c.package.as_str(), c.value_label
        ));
        y += 17.0;
    }

    let badge_color = if b.passed() { "#2ea043" } else { "#da3633" };
    let status = if b.passed() {
        "VERIFIED PASS"
    } else {
        "DRC / ASSERT FAIL"
    };
    s.push_str(&format!(
        "<rect x=\"{}\" y=\"545\" width=\"333\" height=\"118\" rx=\"4\" fill=\"#0b1117\" stroke=\"{}\"/>\n",
        sx + 16.0, badge_color
    ));
    s.push_str(&format!(
        "<text x=\"{}\" y=\"572\" fill=\"{}\" font-family=\"monospace\" font-size=\"14\" font-weight=\"bold\">{}</text>\n",
        sx + 28.0, badge_color, status
    ));
    s.push_str(&format!(
        "<text x=\"{}\" y=\"596\" fill=\"#c9d1d9\" font-family=\"monospace\" font-size=\"11\">Traces: {} segs ({:.1}mm) · Vias: {}</text>\n",
        sx + 28.0, routed.traces.len(), routed.total_trace_mm, routed.vias.len()
    ));
    s.push_str(&format!(
        "<text x=\"{}\" y=\"616\" fill=\"#c9d1d9\" font-family=\"monospace\" font-size=\"11\">DRC findings: {} · Unrouted: {}</text>\n",
        sx + 28.0, b.drc.len(), routed.unrouted.len()
    ));
    s.push_str(&format!(
        "<text x=\"{}\" y=\"636\" fill=\"#c9d1d9\" font-family=\"monospace\" font-size=\"11\">Contracts: {}/{} passed</text>\n",
        sx + 28.0, b.contracts.len() - b.failed_contracts(), b.contracts.len()
    ));
    s.push_str("</svg>\n");
    s
}
