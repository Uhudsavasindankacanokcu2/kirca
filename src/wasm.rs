//! Zero-dependency C-ABI WebAssembly bindings for the live browser Kirca Studio (`docs/kirca.wasm`).
//! Compiles directly with `rustc --target wasm32-unknown-unknown --crate-type cdylib` (0 crates).

use std::cell::RefCell;

use crate::dsl::import_spice_cir;
use crate::eval_source;
use crate::export::{
    export_gerber_zip, export_kicad_pcb, export_kicad_sch, export_touchstone_s2p,
    render_blueprint_svg,
};
use crate::render_png::{render_studio_png, RenderView};
use crate::report::format_eval_json;
use crate::templates::find_template;

thread_local! {
    static INPUT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn kirca_alloc_input(len: usize) -> *mut u8 {
    INPUT_BUF.with(|cell| {
        let mut v = cell.borrow_mut();
        v.clear();
        v.resize(len, 0);
        v.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn kirca_result_ptr() -> *const u8 {
    OUTPUT_BUF.with(|cell| cell.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn kirca_result_len() -> usize {
    OUTPUT_BUF.with(|cell| cell.borrow().len())
}

fn read_input_str() -> String {
    INPUT_BUF.with(|cell| String::from_utf8_lossy(&cell.borrow()).into_owned())
}

fn store_output(bytes: Vec<u8>) -> i32 {
    OUTPUT_BUF.with(|cell| {
        *cell.borrow_mut() = bytes;
    });
    0
}

fn store_error(msg: String) -> i32 {
    OUTPUT_BUF.with(|cell| {
        *cell.borrow_mut() = msg.into_bytes();
    });
    1
}

#[no_mangle]
pub extern "C" fn kirca_wasm_template() -> i32 {
    let raw = read_input_str();
    let (id, want_fixed) = match raw.strip_suffix(":fixed") {
        Some(base) => (base, true),
        None => (raw.as_str(), false),
    };
    match find_template(id) {
        Some(t) => {
            if want_fixed {
                match t.fixed_spec {
                    Some(f) => store_output(f.as_bytes().to_vec()),
                    None => store_output(t.spec.as_bytes().to_vec()),
                }
            } else {
                store_output(t.spec.as_bytes().to_vec())
            }
        }
        None => store_error(format!("unknown template '{}'", raw)),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_import_spice() -> i32 {
    let cir = read_input_str();
    match import_spice_cir(&cir) {
        Ok(kirc) => store_output(kirc.into_bytes()),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_eval_json() -> i32 {
    let src = read_input_str();
    match eval_source(&src) {
        Ok(b) => store_output(format_eval_json(&b).into_bytes()),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_render_png(view_code: u32) -> i32 {
    let src = read_input_str();
    let view = match view_code {
        1 => RenderView::Top,
        2 => RenderView::Iso,
        3 => RenderView::Scope,
        4 => RenderView::Xray,
        _ => RenderView::Quad,
    };
    match eval_source(&src) {
        Ok(b) => store_output(render_studio_png(&b, view)),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_blueprint_svg() -> i32 {
    let src = read_input_str();
    match eval_source(&src) {
        Ok(b) => store_output(render_blueprint_svg(&b).into_bytes()),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_gerber_zip() -> i32 {
    let src = read_input_str();
    match eval_source(&src) {
        Ok(b) => store_output(export_gerber_zip(&b)),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_kicad_pcb() -> i32 {
    let src = read_input_str();
    match eval_source(&src) {
        Ok(b) => store_output(export_kicad_pcb(&b).into_bytes()),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_kicad_sch() -> i32 {
    let src = read_input_str();
    match eval_source(&src) {
        Ok(b) => store_output(export_kicad_sch(&b).into_bytes()),
        Err(e) => store_error(e),
    }
}

#[no_mangle]
pub extern "C" fn kirca_wasm_touchstone_s2p() -> i32 {
    let src = read_input_str();
    match eval_source(&src) {
        Ok(b) => store_output(export_touchstone_s2p(&b).into_bytes()),
        Err(e) => store_error(e),
    }
}
