//! Manufacturing DRC + SPICE-coupled IPC-2221 copper trace thermal & SMD package power
//! derating checks, plus inline `assert` hardware contract evaluator.

use crate::dsl::{parse_eng_value, BoardSpec, CompKind, Package};
use crate::router::RoutedBoard;
use crate::spice::SimResult;

#[derive(Debug, Clone)]
pub struct DrcFinding {
    pub rule_id: String,
    pub severity: String, // "error" | "warning"
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct ContractResult {
    pub expr: String,
    pub message: String,
    pub passed: bool,
    pub observed: String,
}

/// IPC-2221 external layer (1 oz = 35 um copper, dT = 10 C rise) max continuous current in Amps.
pub fn ipc2221_trace_ampacity_a(width_mm: f64) -> f64 {
    let width_mils = width_mm / 0.0254;
    let thickness_mils = 1.378; // 1 oz copper
    let area_sq_mils = width_mils * thickness_mils;
    let dt_c = 10.0f64;
    0.048 * dt_c.powf(0.44) * area_sq_mils.powf(0.725)
}

/// IPC-2141 external microstrip characteristic impedance Z0 (ohms) on FR-4 (er = 4.4, 1 oz Cu).
/// Uses standard prepreg height h = 0.20 mm on 4-layer stackups and h = 1.52 mm on 2-layer boards.
pub fn ipc2141_microstrip_z0_ohm(trace_width_mm: f64, layers: usize) -> f64 {
    let er = 4.4f64;
    let h = if layers >= 4 { 0.20 } else { 1.52 };
    let t = 0.035;
    let w = trace_width_mm.max(0.08);
    let ratio = (5.98 * h) / (0.8 * w + t);
    (87.0 / (er + 1.41).sqrt()) * ratio.max(1.05).ln()
}

pub fn run_drc(spec: &BoardSpec, sim: &SimResult, routed: &RoutedBoard) -> Vec<DrcFinding> {
    let mut findings = Vec::new();
    let keepout = 0.30;

    // 1. Board outline keepout check on physical components & pads.
    for pad in &routed.pads {
        let min_x = pad.x_mm - pad.w_mm * 0.5;
        let max_x = pad.x_mm + pad.w_mm * 0.5;
        let min_y = pad.y_mm - pad.h_mm * 0.5;
        let max_y = pad.y_mm + pad.h_mm * 0.5;
        if min_x < keepout
            || min_y < keepout
            || max_x > spec.width_mm - keepout
            || max_y > spec.height_mm - keepout
        {
            findings.push(DrcFinding {
                rule_id: "DRC-BOARD-OUTLINE".to_string(),
                severity: "error".to_string(),
                target: format!("{}:pad{}", pad.comp_id, pad.pad_num),
                detail: format!(
                    "Pad at ({:.2}mm, {:.2}mm) violates {:.2}mm board edge keepout.",
                    pad.x_mm, pad.y_mm, keepout
                ),
            });
        }
    }

    // 2. Courtyard overlap check between physical components.
    let physical: Vec<usize> = spec
        .components
        .iter()
        .enumerate()
        .filter(|(_, c)| c.package != Package::Virtual)
        .map(|(i, _)| i)
        .collect();
    for a_i in 0..physical.len() {
        let ca = &spec.components[physical[a_i]];
        let ga = ca.package.geometry();
        let (aw, ah) = if (ca.rot_deg.abs() % 180) == 90 {
            (ga.body_h, ga.body_w)
        } else {
            (ga.body_w, ga.body_h)
        };
        for &bi in &physical[(a_i + 1)..] {
            let cb = &spec.components[bi];
            let gb = cb.package.geometry();
            let (bw, bh) = if (cb.rot_deg.abs() % 180) == 90 {
                (gb.body_h, gb.body_w)
            } else {
                (gb.body_w, gb.body_h)
            };
            let ox = (aw + bw) * 0.5 - (ca.x_mm - cb.x_mm).abs();
            let oy = (ah + bh) * 0.5 - (ca.y_mm - cb.y_mm).abs();
            if ox > 0.05 && oy > 0.05 {
                findings.push(DrcFinding {
                    rule_id: "DRC-COURTYARD-OVERLAP".to_string(),
                    severity: "error".to_string(),
                    target: format!("{}<->{}", ca.id, cb.id),
                    detail: format!("Component courtyards overlap by {:.2}mm x {:.2}mm.", ox, oy),
                });
            }
        }
    }

    // 3. Unrouted ratsnest airwires.
    for aw in &routed.unrouted {
        findings.push(DrcFinding {
            rule_id: "DRC-UNROUTED".to_string(),
            severity: "error".to_string(),
            target: aw.net.clone(),
            detail: format!(
                "Unrouted net '{}' airwire ({:.2},{:.2}) -> ({:.2},{:.2}).",
                aw.net, aw.x1, aw.y1, aw.x2, aw.y2
            ),
        });
    }

    // 4. SPICE-coupled IPC-2221 copper trace thermal ampacity check (continuous RMS Joule heating)!
    let ampacity = ipc2221_trace_ampacity_a(spec.trace_width_mm);
    for (net, &i_rms) in &sim.net_rms_current {
        if i_rms > ampacity {
            findings.push(DrcFinding {
                rule_id: "DRC-THERMAL-TRACE".to_string(),
                severity: "error".to_string(),
                target: net.clone(),
                detail: format!(
                    "SPICE RMS current {:.1}mA on net '{}' exceeds IPC-2221 1oz limit {:.1}mA for {:.2}mm trace.",
                    i_rms * 1e3,
                    net,
                    ampacity * 1e3,
                    spec.trace_width_mm
                ),
            });
        }
    }

    // 5. SPICE-coupled SMD package thermal power derating check!
    for comp in &spec.components {
        if comp.package == Package::Virtual {
            continue;
        }
        if !matches!(
            comp.kind,
            CompKind::Resistor { .. } | CompKind::Led { .. } | CompKind::Diode { .. }
        ) {
            continue;
        }
        let limit_w = comp.package.geometry().power_limit_w;
        if let Some(m) = sim.comp_metrics.get(&comp.id) {
            if m.p_peak > limit_w {
                findings.push(DrcFinding {
                    rule_id: "DRC-THERMAL-PACKAGE".to_string(),
                    severity: "error".to_string(),
                    target: comp.id.clone(),
                    detail: format!(
                        "{} ({}) dissipates {:.1}mW in SPICE, exceeding package rating {:.1}mW.",
                        comp.id,
                        comp.package.as_str(),
                        m.p_peak * 1e3,
                        limit_w * 1e3
                    ),
                });
            }
        }
    }

    findings
}

/// Evaluate all inline `assert <expr>, "<msg>"` hardware contracts against live SPICE + DRC results.
pub fn evaluate_contracts(
    spec: &BoardSpec,
    sim: &SimResult,
    routed: &RoutedBoard,
    drc: &[DrcFinding],
) -> Vec<ContractResult> {
    let mut results = Vec::with_capacity(spec.asserts.len());
    for a in &spec.asserts {
        let mut obs = Vec::new();
        let passed = eval_bool_expr(&a.raw_expr, spec, sim, routed, drc, &mut obs);
        results.push(ContractResult {
            expr: a.raw_expr.clone(),
            message: a.message.clone(),
            passed,
            observed: if obs.is_empty() {
                if passed {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            } else {
                obs.join(", ")
            },
        });
    }
    results
}

fn eval_bool_expr(
    expr: &str,
    spec: &BoardSpec,
    sim: &SimResult,
    routed: &RoutedBoard,
    drc: &[DrcFinding],
    obs: &mut Vec<String>,
) -> bool {
    // Support top-level `||` then `&&`.
    if expr.contains("||") {
        return expr
            .split("||")
            .any(|part| eval_bool_expr(part.trim(), spec, sim, routed, drc, obs));
    }
    if expr.contains("&&") {
        return expr
            .split("&&")
            .all(|part| eval_bool_expr(part.trim(), spec, sim, routed, drc, obs));
    }

    let ops = [">=", "<=", "==", "!=", ">", "<"];
    for op in ops {
        if let Some(pos) = expr.find(op) {
            let lhs_s = expr[..pos].trim();
            let rhs_s = expr[pos + op.len()..].trim();
            let lv = eval_num_atom(lhs_s, spec, sim, routed, drc);
            let rv = eval_num_atom(rhs_s, spec, sim, routed, drc);
            if let (Some(l), Some(r)) = (lv, rv) {
                obs.push(format!("{}={:.4}", lhs_s, l));
                return match op {
                    ">=" => l >= r - 1e-9,
                    "<=" => l <= r + 1e-9,
                    "==" => (l - r).abs() < 1e-6,
                    "!=" => (l - r).abs() >= 1e-6,
                    ">" => l > r,
                    "<" => l < r,
                    _ => false,
                };
            }
            return false;
        }
    }
    false
}

fn eval_num_atom(
    s: &str,
    spec: &BoardSpec,
    sim: &SimResult,
    routed: &RoutedBoard,
    drc: &[DrcFinding],
) -> Option<f64> {
    let t = s.trim();
    if let Some((fn_name, arg)) = split_fn_call(t) {
        let key = arg.trim().trim_matches('"').trim_matches('\'');
        match fn_name.to_ascii_lowercase().as_str() {
            "dc" => sim.dc_nodes.get(key).copied(),
            "vmin" => sim.tran.as_ref().and_then(|tr| tr.vmin.get(key).copied()),
            "vmax" => sim.tran.as_ref().and_then(|tr| tr.vmax.get(key).copied()),
            "vpp" | "ripple" => sim.tran.as_ref().and_then(|tr| tr.vpp.get(key).copied()),
            "cutoff_hz" | "fc" => sim
                .ac
                .as_ref()
                .and_then(|ac| ac.cutoff_hz.get(key).copied()),
            "current" | "i" => find_comp_metric(sim, key).map(|m| m.i_peak),
            "i_dc" => find_comp_metric(sim, key).map(|m| m.i_dc),
            "power" | "p" => find_comp_metric(sim, key).map(|m| m.p_peak),
            "drc_errors" => Some(drc.iter().filter(|d| d.severity == "error").count() as f64),
            "unrouted" => Some(routed.unrouted.len() as f64),
            "vias" => Some(routed.vias.len() as f64),
            "z0_ohm" | "z0" => Some(ipc2141_microstrip_z0_ohm(spec.trace_width_mm, spec.layers)),
            _ => None,
        }
    } else {
        parse_eng_value(t).ok()
    }
}

fn find_comp_metric<'a>(sim: &'a SimResult, key: &str) -> Option<&'a crate::spice::CompMetrics> {
    if let Some(m) = sim.comp_metrics.get(key) {
        return Some(m);
    }
    sim.comp_metrics
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

fn split_fn_call(s: &str) -> Option<(&str, &str)> {
    let lp = s.find('(')?;
    let rp = s.rfind(')')?;
    if rp <= lp {
        return None;
    }
    Some((s[..lp].trim(), s[lp + 1..rp].trim()))
}
