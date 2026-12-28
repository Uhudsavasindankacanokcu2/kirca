//! Terminal text and structured JSON formatters for `kirca eval`, `kirca mcp`, and WASM studio.

use crate::drc::ipc2141_microstrip_z0_ohm;
use crate::dsl::format_eng;
use crate::json::escape_json;
use crate::EvalBundle;

pub fn format_eval_text(b: &EvalBundle) -> String {
    let status = if b.passed() { "VERIFIED" } else { "FAILED" };
    let mut out = format!(
        "kirca eval  [{}]  board={}  ({:.1}mm x {:.1}mm, {}L, mask={}, {:.2} ms)\n",
        status,
        b.spec.name,
        b.spec.width_mm,
        b.spec.height_mm,
        b.spec.layers,
        b.spec.mask.as_str(),
        b.elapsed_ms
    );
    let z0 = ipc2141_microstrip_z0_ohm(b.spec.trace_width_mm, b.spec.layers);
    out.push_str(&format!(
        "  routing: {} pads, {} trace segs ({:.1} mm), {} vias, {} unrouted, Z0={:.1} ohm (IPC-2141)\n",
        b.routed.pads.len(),
        b.routed.traces.len(),
        b.routed.total_trace_mm,
        b.routed.vias.len(),
        b.routed.unrouted.len(),
        z0
    ));

    out.push_str("\nSPICE Operating Point & Waveforms:\n");
    for (net, v) in &b.sim.dc_nodes {
        let extra_tran = b
            .sim
            .tran
            .as_ref()
            .and_then(|tr| tr.vpp.get(net))
            .map(|vpp| format!("  Vpp={}", format_eng(*vpp, "V")))
            .unwrap_or_default();
        let extra_ac = b
            .sim
            .ac
            .as_ref()
            .and_then(|ac| ac.cutoff_hz.get(net))
            .map(|fc| format!("  f_-3dB={:.1}Hz", fc))
            .unwrap_or_default();
        out.push_str(&format!(
            "  {:<10} DC={:>7.3} V{}{}\n",
            net, v, extra_tran, extra_ac
        ));
    }

    if !b.sim.comp_metrics.is_empty() {
        out.push_str("\nComponent Currents & Thermal Power:\n");
        for m in b.sim.comp_metrics.values() {
            if m.i_peak > 1e-6 || m.p_peak > 1e-6 {
                out.push_str(&format!(
                    "  {:<6} I_peak={:<9} P_peak={}\n",
                    m.id,
                    format_eng(m.i_peak, "A"),
                    format_eng(m.p_peak, "W")
                ));
            }
        }
    }

    if !b.contracts.is_empty() {
        out.push_str("\nHardware Contracts:\n");
        for c in &b.contracts {
            let tag = if c.passed { "PASS" } else { "FAIL" };
            out.push_str(&format!(
                "  [{}] {}  ({})  -- {}\n",
                tag, c.expr, c.observed, c.message
            ));
        }
    }

    out.push_str("\nManufacturing & Thermal DRC:\n");
    if b.drc.is_empty() {
        out.push_str(
            "  0 findings (IPC-2221 ampacity, package derating, clearance, and routing clean).\n",
        );
    } else {
        for f in &b.drc {
            out.push_str(&format!(
                "  [{}] {} ({}) {}\n",
                f.severity.to_ascii_uppercase(),
                f.rule_id,
                f.target,
                f.detail
            ));
        }
    }
    out
}

pub fn format_eval_json(b: &EvalBundle) -> String {
    let nodes: Vec<String> = b
        .sim
        .dc_nodes
        .iter()
        .map(|(k, v)| format!("{}:{:.6}", escape_json(k), v))
        .collect();
    let vpp: Vec<String> = b
        .sim
        .tran
        .as_ref()
        .map(|tr| {
            tr.vpp
                .iter()
                .map(|(k, v)| format!("{}:{:.6}", escape_json(k), v))
                .collect()
        })
        .unwrap_or_default();
    let cutoffs: Vec<String> = b
        .sim
        .ac
        .as_ref()
        .map(|ac| {
            ac.cutoff_hz
                .iter()
                .map(|(k, v)| format!("{}:{:.2}", escape_json(k), v))
                .collect()
        })
        .unwrap_or_default();
    let comps: Vec<String> = b
        .sim
        .comp_metrics
        .values()
        .map(|m| {
            format!(
                "{{\"id\":{},\"i_peak_a\":{:.6},\"p_peak_w\":{:.6}}}",
                escape_json(&m.id),
                m.i_peak,
                m.p_peak
            )
        })
        .collect();
    let drc: Vec<String> = b
        .drc
        .iter()
        .map(|f| {
            format!(
                "{{\"rule_id\":{},\"severity\":{},\"target\":{},\"detail\":{}}}",
                escape_json(&f.rule_id),
                escape_json(&f.severity),
                escape_json(&f.target),
                escape_json(&f.detail)
            )
        })
        .collect();
    let contracts: Vec<String> = b
        .contracts
        .iter()
        .map(|c| {
            format!(
                "{{\"expr\":{},\"message\":{},\"passed\":{},\"observed\":{}}}",
                escape_json(&c.expr),
                escape_json(&c.message),
                c.passed,
                escape_json(&c.observed)
            )
        })
        .collect();

    format!(
        "{{\n  \"board\": {},\n  \"passed\": {},\n  \"width_mm\": {:.2},\n  \"height_mm\": {:.2},\n  \"layers\": {},\n  \"mask\": {},\n  \"pads\": {},\n  \"traces\": {},\n  \"total_trace_mm\": {:.2},\n  \"vias\": {},\n  \"unrouted\": {},\n  \"dc_nodes\": {{{}}},\n  \"tran_vpp\": {{{}}},\n  \"ac_cutoff_hz\": {{{}}},\n  \"components\": [{}],\n  \"drc\": [{}],\n  \"contracts\": [{}],\n  \"elapsed_ms\": {:.3}\n}}\n",
        escape_json(&b.spec.name),
        b.passed(),
        b.spec.width_mm,
        b.spec.height_mm,
        b.spec.layers,
        escape_json(b.spec.mask.as_str()),
        b.routed.pads.len(),
        b.routed.traces.len(),
        b.routed.total_trace_mm,
        b.routed.vias.len(),
        b.routed.unrouted.len(),
        nodes.join(", "),
        vpp.join(", "),
        cutoffs.join(", "),
        comps.join(", "),
        drc.join(", "),
        contracts.join(", "),
        b.elapsed_ms
    )
}
