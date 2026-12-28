use std::env;
use std::fs;
use std::io::{self, Read};
use std::process;

use kirca::dsl::import_spice_cir;
use kirca::eval_source;
use kirca::export::{
    export_gerber_zip, export_kicad_pcb, export_kicad_sch, export_spice_cir, export_touchstone_s2p,
    render_blueprint_svg,
};
use kirca::mcp::serve_stdio;
use kirca::render_png::{render_studio_png, RenderView};
use kirca::report::{format_eval_json, format_eval_text};
use kirca::selftest::{run_bench, run_selftest};
use kirca::templates::{all_templates, find_template};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        "kirca {VERSION} - Pure-Rust headless SPICE circuit simulator, 2-layer PCB auto-router, IPC-2221 thermal DRC, and Gerber/KiCad engine

USAGE:
  kirca <COMMAND> [ARGS]

COMMANDS:
  eval <FILE.kirc|TEMPLATE|-> [--render OUT.png] [--view quad|top|iso|scope|xray]
                              [--draw OUT.svg] [--fab OUT.zip] [--kicad OUT.kicad_pcb]
                              [--sch OUT.kicad_sch] [--netlist OUT.cir] [--s2p OUT.s2p]
                              [--strict] [--json]
                        Simulate SPICE (.op/.tran/.ac), auto-route 2L/4L PCB (45-deg mitered), run IPC-2221/IPC-2141 DRC, check contracts, and emit artifacts
  import <FILE.cir|-> [-o OUT.kirc]
                        Convert a standard SPICE .cir netlist into an auto-placed .kirc board spec
  templates [--show <ID>] [--fixed] [--verify-all]
                        List, print, or verify all 8 built-in hardware reference designs
  mcp                   Run 4-tool stdio JSON-RPC 2.0 MCP server
  selftest              Run 36 built-in deterministic physics, routing, DRC, and export tests
  bench                 Benchmark full end-to-end SPICE + routing + PNG + Gerber pipeline

FLAGS:
  -h, --help            Print help
  -V, --version         Print version"
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print_help();
        return;
    }
    if args[0] == "-V" || args[0] == "--version" || args[0] == "version" {
        println!("kirca {}", VERSION);
        return;
    }
    let cmd = args[0].as_str();
    let rest = &args[1..];
    if rest.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return;
    }

    let code = match cmd {
        "eval" => cmd_eval(rest),
        "import" => cmd_import(rest),
        "templates" => cmd_templates(rest),
        "mcp" => match serve_stdio() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("mcp error: {}", e);
                1
            }
        },
        "selftest" => {
            println!("Running kirca {} self-tests...", VERSION);
            match run_selftest() {
                Ok(n) => {
                    println!("All {}/{} self-tests passed.", n, n);
                    0
                }
                Err(e) => {
                    eprintln!("{}", e);
                    1
                }
            }
        }
        "bench" => match run_bench() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("bench error: {}", e);
                1
            }
        },
        other => {
            eprintln!("unknown command: {} (run `kirca --help`)", other);
            2
        }
    };
    process::exit(code);
}

fn load_input(target: &str) -> Result<String, String> {
    if target == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("stdin read failed: {}", e))?;
        return Ok(buf);
    }
    if let Some(t) = find_template(target) {
        return Ok(t.spec.to_string());
    }
    fs::read_to_string(target).map_err(|e| format!("read {}: {}", target, e))
}

fn cmd_eval(args: &[String]) -> i32 {
    let mut target: Option<String> = None;
    let mut render_path: Option<String> = None;
    let mut view = RenderView::Quad;
    let mut draw_path: Option<String> = None;
    let mut fab_path: Option<String> = None;
    let mut kicad_path: Option<String> = None;
    let mut sch_path: Option<String> = None;
    let mut netlist_path: Option<String> = None;
    let mut s2p_path: Option<String> = None;
    let mut strict = false;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--render" if i + 1 < args.len() => {
                render_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--view" if i + 1 < args.len() => {
                view = RenderView::parse(&args[i + 1]);
                i += 2;
            }
            "--draw" if i + 1 < args.len() => {
                draw_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--fab" if i + 1 < args.len() => {
                fab_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--kicad" if i + 1 < args.len() => {
                kicad_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--sch" if i + 1 < args.len() => {
                sch_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--netlist" if i + 1 < args.len() => {
                netlist_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--s2p" if i + 1 < args.len() => {
                s2p_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--strict" => {
                strict = true;
                i += 1;
            }
            "--json" => {
                as_json = true;
                i += 1;
            }
            other if target.is_none() => {
                target = Some(other.to_string());
                i += 1;
            }
            _ => i += 1,
        }
    }

    let Some(t) = target else {
        eprintln!("usage: kirca eval <FILE.kirc|TEMPLATE|-> [--render OUT.png] [--fab OUT.zip] [--kicad OUT.kicad_pcb]");
        return 2;
    };
    let src = match load_input(&t) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    let bundle = match eval_source(&src) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("eval error: {}", e);
            return 2;
        }
    };

    if let Some(p) = render_path {
        let png = render_studio_png(&bundle, view);
        if let Err(e) = fs::write(&p, &png) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }
    if let Some(p) = draw_path {
        let svg = render_blueprint_svg(&bundle);
        if let Err(e) = fs::write(&p, &svg) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }
    if let Some(p) = fab_path {
        let zip = export_gerber_zip(&bundle);
        if let Err(e) = fs::write(&p, &zip) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }
    if let Some(p) = kicad_path {
        let pcb = export_kicad_pcb(&bundle);
        if let Err(e) = fs::write(&p, &pcb) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }
    if let Some(p) = sch_path {
        let sch = export_kicad_sch(&bundle);
        if let Err(e) = fs::write(&p, &sch) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }
    if let Some(p) = netlist_path {
        let cir = export_spice_cir(&bundle.spec);
        if let Err(e) = fs::write(&p, &cir) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }
    if let Some(p) = s2p_path {
        let s2p = export_touchstone_s2p(&bundle);
        if let Err(e) = fs::write(&p, &s2p) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
    }

    if as_json {
        print!("{}", format_eval_json(&bundle));
    } else {
        print!("{}", format_eval_text(&bundle));
    }

    if !bundle.passed() && strict {
        3
    } else {
        0
    }
}

fn cmd_import(args: &[String]) -> i32 {
    let mut target: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" if i + 1 < args.len() => {
                out_path = Some(args[i + 1].clone());
                i += 2;
            }
            other if target.is_none() => {
                target = Some(other.to_string());
                i += 1;
            }
            _ => i += 1,
        }
    }
    let Some(t) = target else {
        eprintln!("usage: kirca import <FILE.cir|-> [-o OUT.kirc]");
        return 2;
    };
    let raw = match load_input(&t) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };
    let kirc = match import_spice_cir(&raw) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("import error: {}", e);
            return 2;
        }
    };
    if let Some(p) = out_path {
        if let Err(e) = fs::write(&p, &kirc) {
            eprintln!("write {}: {}", p, e);
            return 1;
        }
        println!("Wrote .kirc board spec to {} ({} bytes).", p, kirc.len());
    } else {
        print!("{}", kirc);
    }
    0
}

fn cmd_templates(args: &[String]) -> i32 {
    let mut show: Option<String> = None;
    let mut fixed = false;
    let mut verify_all = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--show" if i + 1 < args.len() => {
                show = Some(args[i + 1].clone());
                i += 2;
            }
            "--fixed" => {
                fixed = true;
                i += 1;
            }
            "--verify-all" => {
                verify_all = true;
                i += 1;
            }
            other if show.is_none() => {
                show = Some(other.to_string());
                i += 1;
            }
            _ => i += 1,
        }
    }
    if verify_all {
        for t in all_templates() {
            match eval_source(t.spec) {
                Ok(b) => {
                    println!(
                        "  {:<22} {:<8} ({:>2} segs, {:>2} vias, {} drc, {:.2} ms)",
                        t.id,
                        if b.passed() { "PASS" } else { "FAIL" },
                        b.routed.traces.len(),
                        b.routed.vias.len(),
                        b.drc.len(),
                        b.elapsed_ms
                    );
                }
                Err(e) => {
                    eprintln!("FAIL {}: {}", t.id, e);
                    return 1;
                }
            }
        }
        return 0;
    }
    if let Some(id) = show {
        let Some(t) = find_template(&id) else {
            eprintln!("unknown template: {}", id);
            return 1;
        };
        let s = if fixed {
            t.fixed_spec.unwrap_or(t.spec)
        } else {
            t.spec
        };
        print!("{}", s);
        return 0;
    }
    println!("Built-in kirca hardware templates (run `kirca eval <id>` or `kirca templates --verify-all`):");
    for t in all_templates() {
        println!("  {:<22} [{:<13}] {}", t.id, t.category, t.summary);
    }
    0
}
