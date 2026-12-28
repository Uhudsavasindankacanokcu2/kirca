//! 28 built-in deterministic physics, SPICE accuracy, 2-layer A* routing, IPC-2221 DRC,
//! PNG/SVG/KiCad/Gerber ZIP integrity, and MCP verification tests + full-pipeline benchmark.

use crate::drc::{ipc2141_microstrip_z0_ohm, ipc2221_trace_ampacity_a};
use crate::dsl::{import_spice_cir, parse_eng_value};
use crate::eval_source;
use crate::export::{
    export_gerber_zip, export_kicad_pcb, export_kicad_sch, export_spice_cir, export_touchstone_s2p,
    render_blueprint_svg,
};
use crate::render_png::{render_studio_png, RenderView};
use crate::report::{format_eval_json, format_eval_text};
use crate::templates::{all_templates, find_template};

fn check(ok: bool, msg: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(msg.to_string())
    }
}

fn approx(got: f64, want: f64, tol: f64, label: &str) -> Result<(), String> {
    if (got - want).abs() <= tol {
        Ok(())
    } else {
        Err(format!(
            "{}: got {:.6}, expected {:.6} +/- {:.6}",
            label, got, want, tol
        ))
    }
}

pub fn run_selftest() -> Result<usize, String> {
    type TestCase = (&'static str, fn() -> Result<(), String>);
    let cases: Vec<TestCase> = vec![
        ("01_eng_unit_suffix_parser", t01_units),
        ("02_dc_resistor_voltage_divider_exact", t02_dc_divider),
        ("03_dc_wheatstone_bridge_current_exact", t03_wheatstone),
        ("04_dc_current_source_ohms_law", t04_isource),
        ("05_dc_shockley_diode_forward_drop", t05_diode),
        ("06_dc_led_current_and_power_exact", t06_led),
        ("07_dc_ldo_3v3_regulation_and_dropout", t07_ldo),
        ("08_dc_opamp_noninverting_2x_gain", t08_opamp),
        ("09_dc_mosfet_n_triode_and_cutoff", t09_mosfet),
        ("10_tran_rc_step_63pct_tau_accuracy", t10_tran_rc),
        ("11_tran_lc_buck_pwm_ripple_filtering", t11_tran_buck),
        ("12_ac_rc_lowpass_minus_3db_cutoff", t12_ac_bode),
        ("13_ac_rc_phase_shift_minus_45deg", t13_ac_phase),
        ("14_spice_cir_netlist_importer", t14_spice_import),
        ("15_auto_placement_unplaced_components", t15_auto_place),
        ("16_astar_2layer_routing_zero_unrouted", t16_router_clean),
        ("17_astar_crossing_nets_inserts_via", t17_router_via),
        ("18_drc_courtyard_overlap_detected", t18_drc_overlap),
        ("19_drc_board_outline_keepout_detected", t19_drc_outline),
        (
            "20_drc_spice_coupled_ipc2221_thermal_trace",
            t20_drc_thermal_trace,
        ),
        (
            "21_drc_spice_coupled_0603_package_power",
            t21_drc_package_power,
        ),
        (
            "22_inline_assert_pass_and_fail_diagnostics",
            t22_assert_contracts,
        ),
        ("23_all_8_reference_templates_verified", t23_templates),
        ("24_png_studio_quad_and_single_views_valid", t24_png_valid),
        ("25_svg_blueprint_and_spice_cir_export", t25_svg_cir),
        ("26_kicad8_sexpr_pcb_export", t26_kicad),
        ("27_gerber_rs274x_excellon_pkzip_export", t27_gerber_zip),
        (
            "28_json_text_reports_and_mcp_roundtrip",
            t28_reports_and_mcp,
        ),
        ("29_4layer_planes_and_stitching_vias", t29_4layer_planes),
        ("30_4layer_gerber_and_kicad_zones", t30_4layer_exports),
        ("31_spice_subckt_macro_expansion", t31_spice_subckt),
        ("32_touchstone_s2p_export", t32_touchstone_s2p),
        ("33_45deg_mitered_pcb_routing", t33_45deg_mitered_routing),
        ("34_ipc2141_microstrip_z0_impedance", t34_ipc2141_z0),
        ("35_zener_and_bjt_series_regulator", t35_zener_bjt),
        ("36_kicad8_schematic_export", t36_kicad_sch),
    ];

    for (name, f) in &cases {
        f().map_err(|e| format!("FAIL {}: {}", name, e))?;
        println!("  [PASS] {}", name);
    }
    Ok(cases.len())
}

fn t01_units() -> Result<(), String> {
    approx(parse_eng_value("4.7k")?, 4700.0, 1e-6, "4.7k")?;
    approx(parse_eng_value("10u")?, 10e-6, 1e-12, "10u")?;
    approx(parse_eng_value("100n")?, 100e-9, 1e-15, "100n")?;
    approx(parse_eng_value("22p")?, 22e-12, 1e-18, "22p")?;
    approx(parse_eng_value("1.5MHz")?, 1.5e6, 1.0, "1.5MHz")?;
    approx(parse_eng_value("42mm")?, 42.0, 1e-6, "42mm")?;
    approx(parse_eng_value("25mA")?, 0.025, 1e-9, "25mA")
}

fn t02_dc_divider() -> Result<(), String> {
    let b = eval_source(
        r#"board "div" size=(30mm, 20mm) {
          v1 = vsource("V1", pos=VIN, neg=GND, dc=10.0)
          r1 = resistor("R1", 0603, val=3k, a=VIN, b=VOUT)
          r2 = resistor("R2", 0603, val=1k, a=VOUT, b=GND)
        }"#,
    )?;
    approx(b.sim.dc_nodes["VOUT"], 2.5, 1e-4, "10V * 1k/(3k+1k) = 2.5V")
}

fn t03_wheatstone() -> Result<(), String> {
    let b = eval_source(
        r#"board "bridge" size=(40mm, 26mm) {
          v1 = vsource("V1", pos=VIN, neg=GND, dc=10.0)
          r1 = resistor("R1", 0603, val=1k, a=VIN, b=NA)
          r2 = resistor("R2", 0603, val=1k, a=NA, b=GND)
          r3 = resistor("R3", 0603, val=2k, a=VIN, b=NB)
          r4 = resistor("R4", 0603, val=2k, a=NB, b=GND)
          rb = resistor("RB", 0603, val=500, a=NA, b=NB)
        }"#,
    )?;
    approx(
        b.sim.dc_nodes["NA"] - b.sim.dc_nodes["NB"],
        0.0,
        1e-6,
        "balanced bridge delta",
    )
}

fn t04_isource() -> Result<(), String> {
    let b = eval_source(
        r#"board "isrc" size=(30mm, 20mm) {
          i1 = isource("I1", pos=GND, neg=VOUT, dc=5mA)
          r1 = resistor("R1", 0603, val=1k, a=VOUT, b=GND)
        }"#,
    )?;
    approx(b.sim.dc_nodes["VOUT"], 5.0, 1e-4, "5mA * 1k = 5V")
}

fn t05_diode() -> Result<(), String> {
    let b = eval_source(
        r#"board "dio" size=(30mm, 20mm) {
          v1 = vsource("V1", pos=VIN, neg=GND, dc=5.0)
          r1 = resistor("R1", 0603, val=430, a=VIN, b=NA)
          d1 = diode("D1", 0805, vf=0.7, a=NA, k=GND)
        }"#,
    )?;
    approx(b.sim.dc_nodes["NA"], 0.70, 0.06, "silicon diode Vf")
}

fn t06_led() -> Result<(), String> {
    let b = eval_source(
        r#"board "led" size=(30mm, 20mm) {
          v1 = vsource("V1", pos=VIN, neg=GND, dc=5.0)
          r1 = resistor("R1", 0603, val=300, a=VIN, b=NL)
          d1 = led("D1", 0603, color=amber, vf=2.0, a=NL, k=GND)
        }"#,
    )?;
    // I = (5.0 - 2.0) / 300 = 10 mA
    approx(
        b.sim.comp_metrics["D1"].i_dc,
        0.010,
        0.001,
        "LED 10mA drive",
    )?;
    approx(b.sim.comp_metrics["R1"].p_dc, 0.030, 0.004, "R1 30mW power")
}

fn t07_ldo() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    approx(b.sim.dc_nodes["V3V3"], 3.3, 0.02, "LDO regulated 3.3V")
}

fn t08_opamp() -> Result<(), String> {
    let b = eval_source(find_template("opamp-noninverting-2x").unwrap().spec)?;
    approx(b.sim.dc_nodes["VOUT"], 2.50, 0.02, "2x opamp DC gain")
}

fn t09_mosfet() -> Result<(), String> {
    let b = eval_source(find_template("mosfet-lowside-pwm").unwrap().spec)?;
    check(
        b.sim.dc_nodes["DRAIN"] < 0.35 && b.sim.tran.as_ref().unwrap().vmax["DRAIN"] > 4.5,
        "MOSFET switch low/high swing",
    )
}

fn t10_tran_rc() -> Result<(), String> {
    // R = 1k, C = 1u -> tau = 1ms. At t = 1ms (step 100 of dt=10us), V(VOUT) ~ 5 * (1 - 1/e) = 3.1606 V.
    let b = eval_source(
        r#"board "rc_step" size=(36mm, 24mm) {
          v1 = vsource("V1", pos=VIN, neg=GND, dc=5.0, pulse=(0.0, 5.0, 10ms, 10ms))
          r1 = resistor("R1", 0603, val=1k, a=VIN, b=VOUT)
          c1 = capacitor("C1", 0603, val=1u, a=VOUT, b=GND)
          sim tran(dt=10us, stop=2ms)
        }"#,
    )?;
    let tr = b.sim.tran.as_ref().ok_or("missing tran")?;
    let v_tau = tr.nets["VOUT"][100];
    approx(v_tau, 3.1606, 0.08, "RC step at t=1*tau")
}

fn t11_tran_buck() -> Result<(), String> {
    let b = eval_source(find_template("buck-lc-filter").unwrap().spec)?;
    check(b.passed(), "buck-lc-filter must pass all contracts and DRC")
}

fn t12_ac_bode() -> Result<(), String> {
    let b = eval_source(find_template("rc-lowpass-1khz").unwrap().spec)?;
    let fc = b.sim.ac.as_ref().unwrap().cutoff_hz["VOUT"];
    // Theoretical f_c = 1 / (2*pi*1000*100e-9) = 1591.55 Hz
    approx(fc, 1591.55, 25.0, "RC lowpass -3dB cutoff Hz")
}

fn t13_ac_phase() -> Result<(), String> {
    let b = eval_source(find_template("rc-lowpass-1khz").unwrap().spec)?;
    let ac = b.sim.ac.as_ref().unwrap();
    // Find frequency closest to 1591.5 Hz and verify phase is near -45 deg.
    let mut best_i = 0;
    let mut best_d = f64::INFINITY;
    for (i, &f) in ac.freqs_hz.iter().enumerate() {
        let d = (f - 1591.55).abs();
        if d < best_d {
            best_d = d;
            best_i = i;
        }
    }
    let ph = ac.phase_deg["VOUT"][best_i];
    approx(ph, -45.0, 4.0, "RC phase at cutoff")
}

fn t14_spice_import() -> Result<(), String> {
    let cir =
        "* RC Filter\nV1 in 0 DC 5 AC 1\nR1 in out 1k\nC1 out 0 100n\n.ac dec 20 50 100k\n.end\n";
    let kirc = import_spice_cir(cir)?;
    let b = eval_source(&kirc)?;
    approx(b.sim.dc_nodes["out"], 5.0, 1e-3, "imported SPICE DC")?;
    let fc = b.sim.ac.as_ref().unwrap().cutoff_hz["out"];
    approx(fc, 1591.55, 45.0, "imported SPICE AC cutoff")
}

fn t15_auto_place() -> Result<(), String> {
    let b = eval_source(
        r#"board "auto" size=(40mm, 26mm) {
          v1 = vsource("V1", pos=VCC, neg=GND, dc=3.3)
          r1 = resistor("R1", 0603, val=1k, a=VCC, b=MID)
          r2 = resistor("R2", 0603, val=1k, a=MID, b=GND)
          c1 = capacitor("C1", 0603, val=100n, a=MID, b=GND)
        }"#,
    )?;
    check(
        b.routed.unrouted.is_empty() && b.drc.is_empty(),
        "auto-placed board must route cleanly with 0 DRC",
    )
}

fn t16_router_clean() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    check(
        b.routed.unrouted.is_empty() && !b.routed.traces.is_empty() && b.drc.is_empty(),
        "usb-ldo-3v3 must route 100% cleanly",
    )
}

fn t17_router_via() -> Result<(), String> {
    // Two crossing diagonal nets force the 2-layer router to drop at least one plated via.
    let b = eval_source(
        r#"board "cross" size=(32mm, 24mm) layers=2 {
          r1 = resistor("R1", 0603, val=1k, at=(8mm, 6mm), a=NETA, b=GND)
          r2 = resistor("R2", 0603, val=1k, at=(24mm, 18mm), a=NETA, b=GND)
          r3 = resistor("R3", 0603, val=1k, at=(8mm, 18mm), a=NETB, b=GND)
          r4 = resistor("R4", 0603, val=1k, at=(24mm, 6mm), a=NETB, b=GND)
        }"#,
    )?;
    check(
        b.routed.unrouted.is_empty() && !b.routed.vias.is_empty(),
        "crossing nets should route 100% using a B.Cu via",
    )
}

fn t18_drc_overlap() -> Result<(), String> {
    let b = eval_source(
        r#"board "ov" size=(30mm, 20mm) {
          r1 = resistor("R1", 0805, val=1k, at=(15mm, 10mm), a=VCC, b=GND)
          r2 = resistor("R2", 0805, val=1k, at=(15.5mm, 10mm), a=VCC, b=GND)
        }"#,
    )?;
    check(
        b.drc.iter().any(|f| f.rule_id == "DRC-COURTYARD-OVERLAP"),
        "overlapping components must trigger DRC-COURTYARD-OVERLAP",
    )
}

fn t19_drc_outline() -> Result<(), String> {
    let b = eval_source(
        r#"board "edge" size=(30mm, 20mm) {
          r1 = resistor("R1", 0805, val=1k, at=(0.5mm, 10mm), a=VCC, b=GND)
        }"#,
    )?;
    check(
        b.drc.iter().any(|f| f.rule_id == "DRC-BOARD-OUTLINE"),
        "pad near edge must trigger DRC-BOARD-OUTLINE",
    )
}

fn t20_drc_thermal_trace() -> Result<(), String> {
    // 0.15 mm external 1oz copper trace has IPC-2221 10C-rise limit ~605 mA;
    // 5V / 2 ohm = 2.5 A must trigger DRC-THERMAL-TRACE.
    check(
        (0.55..0.65).contains(&ipc2221_trace_ampacity_a(0.15)),
        "IPC-2221 ampacity sanity",
    )?;
    let b = eval_source(
        r#"board "hot_trace" size=(36mm, 24mm) trace=0.15mm {
          v1 = vsource("V1", pos=VHIGH, neg=GND, dc=5.0)
          r1 = resistor("R1", 1206, val=2, at=(18mm, 12mm), a=VHIGH, b=GND)
        }"#,
    )?;
    check(
        b.drc.iter().any(|f| f.rule_id == "DRC-THERMAL-TRACE"),
        "2.5A on 0.15mm trace must trigger DRC-THERMAL-TRACE",
    )
}

fn t21_drc_package_power() -> Result<(), String> {
    let b = eval_source(find_template("led-overcurrent-bug").unwrap().spec)?;
    check(
        b.drc.iter().any(|f| f.rule_id == "DRC-THERMAL-PACKAGE") && !b.passed(),
        "led-overcurrent-bug must trigger DRC-THERMAL-PACKAGE",
    )?;
    let fixed = eval_source(
        find_template("led-overcurrent-bug")
            .unwrap()
            .fixed_spec
            .unwrap(),
    )?;
    check(fixed.passed(), "led-overcurrent-bug fixed spec must pass")
}

fn t22_assert_contracts() -> Result<(), String> {
    let b = eval_source(
        r#"board "ctr" size=(30mm, 20mm) {
          v1 = vsource("V1", pos=VIN, neg=GND, dc=5.0)
          r1 = resistor("R1", 0603, val=1k, a=VIN, b=VOUT)
          r2 = resistor("R2", 0603, val=1k, a=VOUT, b=GND)
          assert dc(VOUT) >= 2.4 && dc(VOUT) <= 2.6, "ok"
          assert dc(VOUT) >= 4.0, "expected fail"
        }"#,
    )?;
    check(
        b.contracts.len() == 2 && b.contracts[0].passed && !b.contracts[1].passed && !b.passed(),
        "inline assert contract evaluation failed",
    )
}

fn t23_templates() -> Result<(), String> {
    check(all_templates().len() == 8, "expected 8 built-in templates")?;
    for t in all_templates() {
        let b = eval_source(t.spec)?;
        if t.id == "led-overcurrent-bug" {
            check(!b.passed(), "buggy template must fail")?;
            let fb = eval_source(t.fixed_spec.unwrap())?;
            check(fb.passed(), "fixed template must pass")?;
        } else {
            check(b.passed(), &format!("template '{}' failed", t.id))?;
        }
    }
    Ok(())
}

fn t24_png_valid() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    let png = render_studio_png(&b, RenderView::Quad);
    check(
        png.len() > 20_000
            && &png[0..8] == b"\x89PNG\r\n\x1a\n"
            && &png[12..16] == b"IHDR"
            && &png[png.len() - 8..png.len() - 4] == b"IEND",
        "quad PNG header/trailer invalid",
    )?;
    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    check(w == 1200 && h == 820, "quad PNG must be 1200x820")?;
    let iso = render_studio_png(&b, RenderView::Iso);
    check(
        iso.len() > 10_000 && &iso[0..8] == b"\x89PNG\r\n\x1a\n",
        "iso PNG invalid",
    )
}

fn t25_svg_cir() -> Result<(), String> {
    let b = eval_source(find_template("rc-lowpass-1khz").unwrap().spec)?;
    let svg = render_blueprint_svg(&b);
    let cir = export_spice_cir(&b.spec);
    check(
        svg.contains("<svg ")
            && svg.contains("KIRCA FABRICATION BLUEPRINT")
            && cir.contains(".ac dec"),
        "SVG blueprint or SPICE .cir export invalid",
    )
}

fn t26_kicad() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    let pcb = export_kicad_pcb(&b);
    check(
        pcb.starts_with("(kicad_pcb")
            && pcb.contains("(version 20240108)")
            && pcb.contains("(footprint ")
            && pcb.contains("(segment ")
            && pcb.contains("Edge.Cuts"),
        "KiCad 8 .kicad_pcb S-expression export invalid",
    )
}

fn t27_gerber_zip() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    let zip = export_gerber_zip(&b);
    let as_lossy = String::from_utf8_lossy(&zip);
    check(
        zip.len() > 1000
            && &zip[0..4] == b"PK\x03\x04"
            && as_lossy.contains("F_Cu.gbr")
            && as_lossy.contains("Edge_Cuts.gbr")
            && as_lossy.contains("drill.drl")
            && as_lossy.contains("bom.csv")
            && as_lossy.contains("cpl.csv")
            && as_lossy.contains("%FSLAX46Y46*%"),
        "Gerber RS-274X + Excellon PKZIP archive invalid",
    )
}

fn t28_reports_and_mcp() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    let txt = format_eval_text(&b);
    let js = format_eval_json(&b);
    check(
        txt.contains("VERIFIED") && js.contains("\"passed\": true") && js.contains("\"V3V3\""),
        "text/json report invalid",
    )?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::mcp::handle_mcp_request;
        let r1 = handle_mcp_request(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#)
            .ok_or("no init")?;
        let r2 = handle_mcp_request(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .ok_or("no list")?;
        let r3 = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"kirca_eval","arguments":{"spec":"usb-ldo-3v3"}}}"#,
        )
        .ok_or("no eval")?;
        check(
            r1.contains("kirca") && r2.contains("kirca_eval") && r3.contains("VERIFIED"),
            "MCP roundtrip failed",
        )?;
    }
    Ok(())
}

fn t29_4layer_planes() -> Result<(), String> {
    let b = eval_source(find_template("rf-4layer-pi-filter").unwrap().spec)?;
    check(
        b.passed()
            && b.spec.layers == 4
            && b.routed.planes.len() == 2
            && b.routed.planes[0].layer_name == "In1.Cu"
            && b.routed.planes[1].layer_name == "In2.Cu"
            && !b.routed.stitching_vias.is_empty(),
        "4-layer stackup must emit In1.Cu/In2.Cu planes and stitching vias",
    )
}

fn t30_4layer_exports() -> Result<(), String> {
    let b = eval_source(find_template("rf-4layer-pi-filter").unwrap().spec)?;
    let pcb = export_kicad_pcb(&b);
    let zip = export_gerber_zip(&b);
    let zip_lossy = String::from_utf8_lossy(&zip);
    check(
        pcb.contains("(1 \"In1.Cu\" power)")
            && pcb.contains("(2 \"In2.Cu\" power)")
            && pcb.contains("(zone (net ")
            && zip_lossy.contains("In1_Cu.gbr")
            && zip_lossy.contains("In2_Cu.gbr")
            && zip_lossy.contains("G36*"),
        "4-layer KiCad zones and In1_Cu/In2_Cu Gerber pours missing",
    )
}

fn t31_spice_subckt() -> Result<(), String> {
    let cir = r#"* Subckt RC Divider
.subckt rc_stage IN OUT
R1 IN OUT 1k
C1 OUT 0 100n
.ends
V1 VIN 0 DC 0 AC 1
X1 VIN VOUT rc_stage
.ac dec 20 10 1Meg
.end
"#;
    let kirc = import_spice_cir(cir)?;
    let b = eval_source(&kirc)?;
    let ac = b.sim.ac.as_ref().ok_or("missing ac sweep after subckt")?;
    let fc = ac.cutoff_hz.get("VOUT").copied().unwrap_or(0.0);
    approx(fc, 1591.5, 80.0, "subckt RC -3dB cutoff Hz")
}

fn t32_touchstone_s2p() -> Result<(), String> {
    let b = eval_source(find_template("rf-4layer-pi-filter").unwrap().spec)?;
    let s2p = export_touchstone_s2p(&b);
    check(
        s2p.contains("# HZ S DB R 50")
            && s2p
                .lines()
                .filter(|l| !l.starts_with('!') && !l.starts_with('#') && !l.trim().is_empty())
                .count()
                >= 50,
        "Touchstone .s2p header or frequency rows invalid",
    )
}

fn t33_45deg_mitered_routing() -> Result<(), String> {
    let b = eval_source(find_template("usb-ldo-3v3").unwrap().spec)?;
    let has_diag = b.routed.traces.iter().any(|seg| {
        let dx = (seg.x2 - seg.x1).abs();
        let dy = (seg.y2 - seg.y1).abs();
        dx > 0.05 && dy > 0.05 && (dx - dy).abs() <= 0.15
    });
    check(
        has_diag && b.routed.unrouted.is_empty(),
        "expected 45-degree chamfered corner segments with zero unrouted nets",
    )
}

fn t34_ipc2141_z0() -> Result<(), String> {
    // 4-layer microstrip (0.25mm trace over 0.20mm FR-4 Er=4.4) is ~64 ohm; 2-layer (1.5mm) is ~128 ohm
    let z4 = ipc2141_microstrip_z0_ohm(0.25, 4);
    let z2 = ipc2141_microstrip_z0_ohm(0.35, 2);
    check(
        (50.0..=80.0).contains(&z4) && (90.0..=150.0).contains(&z2) && z2 > z4,
        &format!("IPC-2141 microstrip Z0 out of range: 4L={z4:.1}, 2L={z2:.1}"),
    )
}

fn t35_zener_bjt() -> Result<(), String> {
    let b = eval_source(find_template("bjt-zener-regulator").unwrap().spec)?;
    let vref = b.sim.dc_nodes.get("VREF").copied().unwrap_or(0.0);
    let vout = b.sim.dc_nodes.get("VOUT").copied().unwrap_or(0.0);
    check(
        b.passed() && (4.95..=5.35).contains(&vref) && (4.10..=4.75).contains(&vout),
        &format!(
            "bjt-zener-regulator failed: passed={} VREF={vref:.3}V VOUT={vout:.3}V",
            b.passed()
        ),
    )
}

fn t36_kicad_sch() -> Result<(), String> {
    let b = eval_source(find_template("bjt-zener-regulator").unwrap().spec)?;
    let sch = export_kicad_sch(&b);
    check(
        sch.contains("(kicad_sch")
            && sch.contains("(version 20231120)")
            && sch.contains("Device:D_Zener")
            && sch.contains("Device:Q_NPN_BEC")
            && sch.contains("(global_label \"VOUT\""),
        "KiCad 8 .kicad_sch missing expected symbols or global_label",
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub fn run_bench() -> Result<(), String> {
    use std::time::Instant;
    let spec = find_template("usb-ldo-3v3").unwrap().spec;
    let t0 = Instant::now();
    let b = eval_source(spec)?;
    let eval_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let png = render_studio_png(&b, RenderView::Quad);
    let png_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let t2 = Instant::now();
    let zip = export_gerber_zip(&b);
    let pcb = export_kicad_pcb(&b);
    let svg = render_blueprint_svg(&b);
    let fab_ms = t2.elapsed().as_secs_f64() * 1000.0;

    println!("kirca bench (usb-ldo-3v3: SPICE .op+.tran + 2L A* route + IPC-2221 DRC + 1200x820 PNG + Gerber ZIP + KiCad 8):");
    println!("  parse+spice+route+drc: {:.2} ms", eval_ms);
    println!(
        "  zero-gpu quad PNG:     {:.2} ms ({} bytes)",
        png_ms,
        png.len()
    );
    println!(
        "  gerber.zip+kicad+svg:  {:.2} ms ({} B zip, {} B kicad, {} B svg)",
        fab_ms,
        zip.len(),
        pcb.len(),
        svg.len()
    );
    println!(
        "  total end-to-end:      {:.2} ms",
        eval_ms + png_ms + fab_ms
    );
    Ok(())
}
