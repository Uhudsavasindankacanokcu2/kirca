pub mod drc;
pub mod dsl;
pub mod export;
pub mod json;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod render_png;
pub mod report;
pub mod router;
pub mod selftest;
pub mod spice;
pub mod templates;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

use crate::drc::{evaluate_contracts, run_drc, ContractResult, DrcFinding};
use crate::dsl::{parse_board, BoardSpec};
use crate::router::{route_board, RoutedBoard};
use crate::spice::{simulate_board, SimResult};

#[derive(Debug, Clone)]
pub struct EvalBundle {
    pub spec: BoardSpec,
    pub sim: SimResult,
    pub routed: RoutedBoard,
    pub drc: Vec<DrcFinding>,
    pub contracts: Vec<ContractResult>,
    pub elapsed_ms: f64,
}

impl EvalBundle {
    pub fn passed(&self) -> bool {
        self.drc.is_empty() && self.contracts.iter().all(|c| c.passed)
    }

    pub fn failed_contracts(&self) -> usize {
        self.contracts.iter().filter(|c| !c.passed).count()
    }
}

/// Parse, SPICE-simulate (DC + transient + AC), 2-layer A* auto-route, run SPICE-coupled
/// IPC-2221 DRC, and check all inline `assert` contracts in one deterministic pass.
pub fn eval_source(src: &str) -> Result<EvalBundle, String> {
    #[cfg(not(target_arch = "wasm32"))]
    let t0 = std::time::Instant::now();

    let spec = parse_board(src)?;
    let sim = simulate_board(&spec)?;
    let routed = route_board(&spec);
    let drc = run_drc(&spec, &sim, &routed);
    let contracts = evaluate_contracts(&spec, &sim, &routed, &drc);

    #[cfg(not(target_arch = "wasm32"))]
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    #[cfg(target_arch = "wasm32")]
    let elapsed_ms = 0.0;

    Ok(EvalBundle {
        spec,
        sim,
        routed,
        drc,
        contracts,
        elapsed_ms,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn selftest_suite_passes() {
        let count = crate::selftest::run_selftest().expect("kirca selftest failed");
        assert_eq!(count, 32);
    }
}
