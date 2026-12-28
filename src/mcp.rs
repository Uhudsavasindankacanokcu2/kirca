//! Compact 4-tool stdio JSON-RPC 2.0 MCP server for `kirca` (<500 tokens/turn).

use std::fs;
use std::io::{self, BufRead, Write};

use crate::dsl::import_spice_cir;
use crate::eval_source;
use crate::export::{
    export_gerber_zip, export_kicad_pcb, export_kicad_sch, export_touchstone_s2p,
    render_blueprint_svg,
};
use crate::json::{escape_json, parse_json, JsonVal};
use crate::render_png::{render_studio_png, RenderView};
use crate::report::{format_eval_json, format_eval_text};
use crate::templates::{all_templates, find_template};

pub fn serve_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let raw = line.map_err(|e| format!("stdin read error: {}", e))?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_mcp_request(trimmed) {
            writeln!(out, "{}", resp).map_err(|e| format!("stdout write error: {}", e))?;
            out.flush().map_err(|e| format!("flush error: {}", e))?;
        }
    }
    Ok(())
}

pub fn handle_mcp_request(line: &str) -> Option<String> {
    let req = parse_json(line).ok()?;
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id_json = match req.get("id") {
        Some(JsonVal::Str(s)) => escape_json(s),
        Some(JsonVal::Num(n)) => format!("{}", *n as i64),
        _ => {
            if method.starts_with("notifications/") {
                return None;
            }
            "null".to_string()
        }
    };

    match method {
        "initialize" => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{{\"name\":\"kirca\",\"version\":\"{}\"}}}}}}",
            id_json,
            env!("CARGO_PKG_VERSION")
        )),
        "notifications/initialized" => None,
        "tools/list" => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"tools\":[{{\"name\":\"kirca_eval\",\"description\":\"SPICE-simulate (.op/.tran/.ac), 2-layer A* auto-route, IPC-2221 thermal DRC check, and optionally render PNG/SVG or export KiCad/Gerber ZIP from a .kirc spec or template.\",\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"spec\":{{\"type\":\"string\"}},\"path\":{{\"type\":\"string\"}},\"render_png\":{{\"type\":\"string\"}},\"blueprint_svg\":{{\"type\":\"string\"}},\"kicad_pcb\":{{\"type\":\"string\"}},\"kicad_sch\":{{\"type\":\"string\"}},\"gerber_zip\":{{\"type\":\"string\"}}}}}}}},{{\"name\":\"kirca_inspect\",\"description\":\"Return structured JSON node voltages, transient ripple, AC -3dB cutoff, component thermal power, and DRC/contract results for a .kirc board.\",\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"spec\":{{\"type\":\"string\"}},\"path\":{{\"type\":\"string\"}}}}}}}},{{\"name\":\"kirca_templates\",\"description\":\"List or fetch built-in reference .kirc hardware specs (e.g. usb-ldo-3v3, rc-lowpass-1khz, buck-lc-filter, led-overcurrent-bug).\",\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"name\":{{\"type\":\"string\"}}}}}}}},{{\"name\":\"kirca_import_spice\",\"description\":\"Convert a standard SPICE .cir netlist into a routable .kirc board specification.\",\"inputSchema\":{{\"type\":\"object\",\"properties\":{{\"netlist\":{{\"type\":\"string\"}}}},\"required\":[\"netlist\"]}}}}]}}}}",
            id_json
        )),
        "tools/call" => {
            let params = req.get("params");
            let tool = params
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            match dispatch_tool(tool, args) {
                Ok(text) => Some(format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}]}}}}",
                    id_json,
                    escape_json(&text)
                )),
                Err(err) => Some(format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"isError\":true,\"content\":[{{\"type\":\"text\",\"text\":{}}}]}}}}",
                    id_json,
                    escape_json(&err)
                )),
            }
        }
        _ => Some(format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":-32601,\"message\":\"method not found\"}}}}",
            id_json
        )),
    }
}

fn load_spec_arg(args: Option<&JsonVal>) -> Result<String, String> {
    if let Some(s) = args.and_then(|a| a.get("spec")).and_then(|v| v.as_str()) {
        if let Some(t) = find_template(s) {
            return Ok(t.spec.to_string());
        }
        return Ok(s.to_string());
    }
    if let Some(p) = args.and_then(|a| a.get("path")).and_then(|v| v.as_str()) {
        if let Some(t) = find_template(p) {
            return Ok(t.spec.to_string());
        }
        return fs::read_to_string(p).map_err(|e| format!("read {}: {}", p, e));
    }
    Err("requires 'spec' or 'path'".to_string())
}

fn dispatch_tool(name: &str, args: Option<&JsonVal>) -> Result<String, String> {
    match name {
        "kirca_eval" => {
            let src = load_spec_arg(args)?;
            let bundle = eval_source(&src)?;
            let mut notes = Vec::new();
            if let Some(out) = args
                .and_then(|a| a.get("render_png"))
                .and_then(|v| v.as_str())
            {
                let png = render_studio_png(&bundle, RenderView::Quad);
                fs::write(out, &png).map_err(|e| format!("write {}: {}", out, e))?;
                notes.push(format!("rendered PNG: {} ({} bytes)", out, png.len()));
            }
            if let Some(out) = args
                .and_then(|a| a.get("blueprint_svg"))
                .and_then(|v| v.as_str())
            {
                let svg = render_blueprint_svg(&bundle);
                fs::write(out, &svg).map_err(|e| format!("write {}: {}", out, e))?;
                notes.push(format!("rendered SVG: {} ({} bytes)", out, svg.len()));
            }
            if let Some(out) = args
                .and_then(|a| a.get("kicad_pcb"))
                .and_then(|v| v.as_str())
            {
                let pcb = export_kicad_pcb(&bundle);
                fs::write(out, &pcb).map_err(|e| format!("write {}: {}", out, e))?;
                notes.push(format!("exported KiCad: {} ({} bytes)", out, pcb.len()));
            }
            if let Some(out) = args
                .and_then(|a| a.get("kicad_sch"))
                .and_then(|v| v.as_str())
            {
                let sch = export_kicad_sch(&bundle);
                fs::write(out, &sch).map_err(|e| format!("write {}: {}", out, e))?;
                notes.push(format!(
                    "exported KiCad schematic: {} ({} bytes)",
                    out,
                    sch.len()
                ));
            }
            if let Some(out) = args
                .and_then(|a| a.get("gerber_zip"))
                .and_then(|v| v.as_str())
            {
                let zip = export_gerber_zip(&bundle);
                fs::write(out, &zip).map_err(|e| format!("write {}: {}", out, e))?;
                notes.push(format!(
                    "exported Gerber ZIP: {} ({} bytes)",
                    out,
                    zip.len()
                ));
            }
            if let Some(out) = args
                .and_then(|a| a.get("touchstone_s2p"))
                .and_then(|v| v.as_str())
            {
                let s2p = export_touchstone_s2p(&bundle);
                fs::write(out, &s2p).map_err(|e| format!("write {}: {}", out, e))?;
                notes.push(format!(
                    "exported Touchstone .s2p: {} ({} bytes)",
                    out,
                    s2p.len()
                ));
            }
            let mut txt = format_eval_text(&bundle);
            for n in notes {
                txt.push_str(&format!("\nartifact: {}\n", n));
            }
            Ok(txt)
        }
        "kirca_inspect" => {
            let src = load_spec_arg(args)?;
            let bundle = eval_source(&src)?;
            Ok(format_eval_json(&bundle))
        }
        "kirca_templates" => {
            if let Some(id) = args.and_then(|a| a.get("name")).and_then(|v| v.as_str()) {
                let t = find_template(id).ok_or_else(|| format!("unknown template '{}'", id))?;
                return Ok(format!(
                    "# {} ({})\n# {}\n\n{}",
                    t.id, t.category, t.summary, t.spec
                ));
            }
            let mut out = String::from("Built-in kirca hardware templates:\n");
            for t in all_templates() {
                out.push_str(&format!("  {:<22} [{}] {}\n", t.id, t.category, t.summary));
            }
            Ok(out)
        }
        "kirca_import_spice" => {
            let net = args
                .and_then(|a| a.get("netlist"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| "kirca_import_spice requires 'netlist'".to_string())?;
            import_spice_cir(net)
        }
        other => Err(format!("unknown tool '{}'", other)),
    }
}
