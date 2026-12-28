//! Clean-room Modified Nodal Analysis (MNA) SPICE engine:
//! - DC operating point (.op) via Newton-Raphson with Shockley diode voltage-step limiting
//! - Transient time-domain solver (.tran) via implicit Backward-Euler companion models
//! - AC small-signal frequency sweep (.ac) via Complex64 MNA solver and -3 dB cutoff extraction

use std::collections::BTreeMap;

use crate::dsl::{BoardSpec, CompKind};

#[derive(Debug, Clone, Copy)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}

impl C64 {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn norm2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn abs(self) -> f64 {
        self.norm2().sqrt()
    }

    pub fn phase_deg(self) -> f64 {
        self.im.atan2(self.re).to_degrees()
    }

    pub fn c_add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }

    pub fn c_sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }

    pub fn c_mul(self, o: Self) -> Self {
        Self::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }

    pub fn c_div(self, o: Self) -> Self {
        let d = o.norm2().max(1e-30);
        Self::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}

#[derive(Debug, Clone)]
pub struct CompMetrics {
    pub id: String,
    pub i_dc: f64,
    pub i_peak: f64,
    pub p_dc: f64,
    pub p_peak: f64,
}

#[derive(Debug, Clone)]
pub struct TranTrace {
    pub times: Vec<f64>,
    pub nets: BTreeMap<String, Vec<f64>>,
    pub vmin: BTreeMap<String, f64>,
    pub vmax: BTreeMap<String, f64>,
    pub vpp: BTreeMap<String, f64>,
}

#[derive(Debug, Clone)]
pub struct AcSweep {
    pub freqs_hz: Vec<f64>,
    pub mag_db: BTreeMap<String, Vec<f64>>,
    pub phase_deg: BTreeMap<String, Vec<f64>>,
    pub cutoff_hz: BTreeMap<String, f64>,
}

#[derive(Debug, Clone)]
pub struct SimResult {
    pub dc_nodes: BTreeMap<String, f64>,
    pub dc_iterations: usize,
    pub comp_metrics: BTreeMap<String, CompMetrics>,
    pub net_peak_current: BTreeMap<String, f64>,
    pub net_rms_current: BTreeMap<String, f64>,
    pub tran: Option<TranTrace>,
    pub ac: Option<AcSweep>,
}

struct NetIndex {
    names: Vec<String>, // index 0 -> node 1 in MNA; GND is 0
    map: BTreeMap<String, usize>,
}

impl NetIndex {
    fn from_spec(spec: &BoardSpec) -> Self {
        let mut map = BTreeMap::new();
        let mut names = Vec::new();
        for c in &spec.components {
            for p in &c.pins {
                if p.is_empty() || p == "GND" {
                    continue;
                }
                if !map.contains_key(p) {
                    let idx = names.len() + 1;
                    map.insert(p.clone(), idx);
                    names.push(p.clone());
                }
            }
        }
        Self { names, map }
    }

    fn node(&self, net: &str) -> usize {
        if net.is_empty() || net == "GND" {
            0
        } else {
            *self.map.get(net).unwrap_or(&0)
        }
    }

    fn num_nodes(&self) -> usize {
        self.names.len()
    }
}

/// Count auxiliary branch-current variables needed in MNA (VSource, Inductor, LDO, OpAmp).
fn assign_branch_indices(spec: &BoardSpec, num_nodes: usize) -> (usize, Vec<Option<usize>>) {
    let mut next = num_nodes;
    let mut map = Vec::with_capacity(spec.components.len());
    for c in &spec.components {
        match c.kind {
            CompKind::VSource { .. }
            | CompKind::Inductor { .. }
            | CompKind::Ldo { .. }
            | CompKind::OpAmp { .. } => {
                map.push(Some(next));
                next += 1;
            }
            _ => map.push(None),
        }
    }
    (next, map)
}

pub fn simulate_board(spec: &BoardSpec) -> Result<SimResult, String> {
    let nets = NetIndex::from_spec(spec);
    let n_nodes = nets.num_nodes();
    let (dim, branch_idx) = assign_branch_indices(spec, n_nodes);
    if dim == 0 {
        return Ok(SimResult {
            dc_nodes: BTreeMap::new(),
            dc_iterations: 0,
            comp_metrics: BTreeMap::new(),
            net_peak_current: BTreeMap::new(),
            net_rms_current: BTreeMap::new(),
            tran: None,
            ac: None,
        });
    }

    // 1. Solve DC Operating Point (.op) via Newton-Raphson.
    let (dc_x, dc_iters) = solve_dc(spec, &nets, &branch_idx, dim)?;
    let mut dc_nodes = BTreeMap::new();
    dc_nodes.insert("GND".to_string(), 0.0);
    for (i, name) in nets.names.iter().enumerate() {
        dc_nodes.insert(name.clone(), dc_x[i]);
    }

    let mut comp_metrics = BTreeMap::new();
    let mut net_peak_current: BTreeMap<String, f64> = BTreeMap::new();
    let mut net_sq_sum: BTreeMap<String, f64> = BTreeMap::new();
    accumulate_comp_metrics(
        spec,
        &nets,
        &branch_idx,
        &dc_x,
        None,
        &mut comp_metrics,
        &mut net_peak_current,
        None,
        true,
    );

    // 2. Solve Transient (.tran) if requested.
    let mut tran_samples = 0usize;
    let tran = if let Some(tcfg) = &spec.tran {
        let trace = solve_tran(
            spec,
            &nets,
            &branch_idx,
            dim,
            &dc_x,
            tcfg.dt,
            tcfg.stop,
            &mut comp_metrics,
            &mut net_peak_current,
            &mut net_sq_sum,
        )?;
        tran_samples = trace.times.len();
        Some(trace)
    } else {
        None
    };

    let mut net_rms_current = BTreeMap::new();
    if tran_samples > 0 {
        for (net, sq) in &net_sq_sum {
            net_rms_current.insert(net.clone(), (sq / tran_samples as f64).sqrt());
        }
    } else {
        net_rms_current = net_peak_current.clone();
    }

    // 3. Solve AC Small-Signal Sweep (.ac) if requested.
    let ac = if let Some(acfg) = &spec.ac {
        let sweep = solve_ac(
            spec,
            &nets,
            &branch_idx,
            dim,
            &dc_x,
            acfg.start_hz,
            acfg.stop_hz,
            acfg.points,
        )?;
        Some(sweep)
    } else {
        None
    };

    Ok(SimResult {
        dc_nodes,
        dc_iterations: dc_iters,
        comp_metrics,
        net_peak_current,
        net_rms_current,
        tran,
        ac,
    })
}

fn node_v(x: &[f64], node: usize) -> f64 {
    if node == 0 {
        0.0
    } else {
        x[node - 1]
    }
}

fn stamp_g(a: &mut [f64], dim: usize, n1: usize, n2: usize, g: f64) {
    if n1 > 0 {
        a[(n1 - 1) * dim + (n1 - 1)] += g;
    }
    if n2 > 0 {
        a[(n2 - 1) * dim + (n2 - 1)] += g;
    }
    if n1 > 0 && n2 > 0 {
        a[(n1 - 1) * dim + (n2 - 1)] -= g;
        a[(n2 - 1) * dim + (n1 - 1)] -= g;
    }
}

fn stamp_i(rhs: &mut [f64], n1: usize, n2: usize, current_from_n1_to_n2: f64) {
    if n1 > 0 {
        rhs[n1 - 1] -= current_from_n1_to_n2;
    }
    if n2 > 0 {
        rhs[n2 - 1] += current_from_n1_to_n2;
    }
}

fn stamp_vsource(
    a: &mut [f64],
    rhs: &mut [f64],
    dim: usize,
    n_pos: usize,
    n_neg: usize,
    b: usize,
    volts: f64,
) {
    if n_pos > 0 {
        a[(n_pos - 1) * dim + b] += 1.0;
        a[b * dim + (n_pos - 1)] += 1.0;
    }
    if n_neg > 0 {
        a[(n_neg - 1) * dim + b] -= 1.0;
        a[b * dim + (n_neg - 1)] -= 1.0;
    }
    rhs[b] += volts;
}

fn diode_iv_g(vd: f64, is_sat: f64, n_ideal: f64) -> (f64, f64) {
    let nvt = n_ideal * 0.02585;
    let vd_clamped = vd.clamp(-20.0, 60.0 * nvt);
    let e = (vd_clamped / nvt).exp();
    let g_min = 1e-12;
    let i = is_sat * (e - 1.0) + vd * g_min;
    let g = (is_sat / nvt) * e + g_min;
    (i, g)
}

fn stamp_nonlinear_devices(
    spec: &BoardSpec,
    nets: &NetIndex,
    branch_idx: &[Option<usize>],
    x_prev: &[f64],
    a: &mut [f64],
    rhs: &mut [f64],
    dim: usize,
) {
    for (ci, comp) in spec.components.iter().enumerate() {
        match &comp.kind {
            CompKind::Diode {
                is_sat, n_ideal, ..
            }
            | CompKind::Led {
                is_sat, n_ideal, ..
            } => {
                let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let nk = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                let vd = node_v(x_prev, na) - node_v(x_prev, nk);
                let (id, gd) = diode_iv_g(vd, *is_sat, *n_ideal);
                let ieq = id - gd * vd;
                stamp_g(a, dim, na, nk, gd);
                stamp_i(rhs, na, nk, ieq);
            }
            CompKind::Ldo {
                vout_target,
                dropout,
            } => {
                // pins: 0=GND, 1=VOUT, 2=VIN, 3=VOUT
                let ng = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or("GND"));
                let no = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                let ni = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                let vin = node_v(x_prev, ni) - node_v(x_prev, ng);
                let reg_v = if vin <= *dropout {
                    (vin * 0.5).max(0.0)
                } else {
                    vout_target.min(vin - dropout)
                };
                // Model quiescent current + input-to-output pass current via small R_in coupling & ideal Vout source.
                stamp_g(a, dim, ni, ng, 1e-4); // ~0.5 mA quiescent load on VIN
                if let Some(b) = branch_idx[ci] {
                    stamp_vsource(a, rhs, dim, no, ng, b, reg_v);
                    // Reflect load current back to VIN so VIN sees realistic LDO supply current!
                    let i_out = x_prev[b];
                    if i_out.abs() > 1e-12 {
                        stamp_i(rhs, ni, ng, (-i_out).max(0.0));
                    }
                }
            }
            CompKind::OpAmp { gain } => {
                // pins: 0=OUT, 1=INN, 2=INP, 3=VEE, 7=VCC
                let n_out = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let n_inn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                let n_inp = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                let n_vee = nets.node(comp.pins.get(3).map(|s| s.as_str()).unwrap_or("GND"));
                let n_vcc = nets.node(comp.pins.get(7).map(|s| s.as_str()).unwrap_or("VCC"));
                // High input impedance so inputs never float to singular matrix.
                stamp_g(a, dim, n_inp, n_inn, 1e-9);
                if let Some(b) = branch_idx[ci] {
                    let v_hi = node_v(x_prev, n_vcc).max(0.0);
                    let v_lo = node_v(x_prev, n_vee);
                    let v_out_cur = node_v(x_prev, n_out);
                    let v_diff = node_v(x_prev, n_inp) - node_v(x_prev, n_inn);
                    let use_rails = v_hi > v_lo + 0.5;
                    if use_rails && v_out_cur > v_hi + 1e-3 && v_diff > 0.0 {
                        stamp_vsource(a, rhs, dim, n_out, 0, b, v_hi);
                    } else if use_rails && v_out_cur < v_lo - 1e-3 && v_diff < 0.0 {
                        stamp_vsource(a, rhs, dim, n_out, 0, b, v_lo);
                    } else {
                        // Linear VCVS: V(out) - gain*(V(inp) - V(inn)) = 0
                        if n_out > 0 {
                            a[(n_out - 1) * dim + b] += 1.0;
                            a[b * dim + (n_out - 1)] += 1.0;
                        }
                        if n_inp > 0 {
                            a[b * dim + (n_inp - 1)] -= *gain;
                        }
                        if n_inn > 0 {
                            a[b * dim + (n_inn - 1)] += *gain;
                        }
                    }
                }
            }
            CompKind::MosfetN { vth, kp } => {
                // pins: 0=Gate, 1=Source, 2=Drain
                let ng = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let ns = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let nd = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                let vgs = node_v(x_prev, ng) - node_v(x_prev, ns);
                let vds = (node_v(x_prev, nd) - node_v(x_prev, ns)).max(0.0);
                // Gate leakage Gmin
                stamp_g(a, dim, ng, ns, 1e-11);
                let (ids, gds, gm) = if vgs <= *vth {
                    (vds * 1e-9, 1e-9, 0.0)
                } else {
                    let vov = vgs - vth;
                    if vds < vov {
                        // Triode (linear) region
                        let i = kp * (vov * vds - 0.5 * vds * vds);
                        let gd = kp * (vov - vds).max(1e-6);
                        let g_m = kp * vds;
                        (i, gd, g_m)
                    } else {
                        // Saturation region with mild channel-length modulation
                        let lambda = 0.01;
                        let i = 0.5 * kp * vov * vov * (1.0 + lambda * vds);
                        let gd = (0.5 * kp * vov * vov * lambda).max(1e-6);
                        let g_m = kp * vov * (1.0 + lambda * vds);
                        (i, gd, g_m)
                    }
                };
                stamp_g(a, dim, nd, ns, gds);
                // Transconductance stamp gm * (Vg - Vs) into Drain-Source
                if nd > 0 && ng > 0 {
                    a[(nd - 1) * dim + (ng - 1)] += gm;
                }
                if nd > 0 && ns > 0 {
                    a[(nd - 1) * dim + (ns - 1)] -= gm;
                }
                if ns > 0 && ng > 0 {
                    a[(ns - 1) * dim + (ng - 1)] -= gm;
                }
                if ns > 0 {
                    a[(ns - 1) * dim + (ns - 1)] += gm;
                }
                let ieq = ids - gds * vds - gm * vgs;
                stamp_i(rhs, nd, ns, ieq);
            }
            CompKind::Zener {
                vz,
                is_sat,
                n_ideal,
                ..
            } => {
                // pins: 0=Anode, 1=Cathode; forward Shockley + reverse Zener breakdown at V(k)-V(a) >= vz
                let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let nk = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let vd = node_v(x_prev, na) - node_v(x_prev, nk);
                let (id_fwd, g_fwd) = diode_iv_g(vd, *is_sat, *n_ideal);
                // Reverse breakdown: C^1-continuous exponential-to-linear Zener model (no Newton limit cycle)
                let v_rev = -vd;
                let vt_z = 0.045;
                let v_lin = vz + 0.12;
                let (id_rev, g_rev) = if v_rev <= v_lin {
                    let arg = ((v_rev - vz) / vt_z).clamp(-40.0, 20.0);
                    let iz = 1e-3 * arg.exp();
                    (iz, (iz / vt_z).max(1e-12))
                } else {
                    let iz0 = 1e-3 * ((v_lin - vz) / vt_z).exp();
                    let g_lin = (iz0 / vt_z).min(0.20);
                    (iz0 + (v_rev - v_lin) * g_lin, g_lin)
                };
                let id = id_fwd - id_rev;
                let g = g_fwd + g_rev;
                let ieq = id - g * vd;
                stamp_g(a, dim, na, nk, g);
                stamp_i(rhs, na, nk, ieq);
            }
            CompKind::BjtNpn {
                beta,
                vbe_on,
                vce_sat,
            } => {
                // pins: 0=Base, 1=Emitter, 2=Collector (Ebers-Moll active/cutoff/saturation linearized)
                let nb = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let ne = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let nc = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                let vbe = node_v(x_prev, nb) - node_v(x_prev, ne);
                let vce = node_v(x_prev, nc) - node_v(x_prev, ne);
                let is_be = 1e-12 * (-(vbe_on - 0.65) / 0.026).exp().clamp(0.05, 20.0);
                let (ib, gpi) = diode_iv_g(vbe, is_be, 1.05);
                let ib_eq = ib - gpi * vbe;
                stamp_g(a, dim, nb, ne, gpi);
                stamp_i(rhs, nb, ne, ib_eq);

                // Collector current Ic = beta * Ib * tanh_clamp(vce / vce_sat)
                let sat_scale = if vce <= 0.0 {
                    0.0
                } else if vce < *vce_sat * 2.0 {
                    (vce / (*vce_sat * 2.0)).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let ic = beta * ib * sat_scale;
                let gm = (beta * gpi * sat_scale).clamp(0.0, 5.0);
                let go = if vce < *vce_sat * 2.0 && ib > 1e-9 {
                    (beta * ib / (*vce_sat * 2.0)).clamp(1e-9, 2.0)
                } else {
                    (ic * 0.01).clamp(1e-9, 0.05)
                };
                stamp_g(a, dim, nc, ne, go);
                if nc > 0 && nb > 0 {
                    a[(nc - 1) * dim + (nb - 1)] += gm;
                }
                if nc > 0 && ne > 0 {
                    a[(nc - 1) * dim + (ne - 1)] -= gm;
                }
                if ne > 0 && nb > 0 {
                    a[(ne - 1) * dim + (nb - 1)] -= gm;
                }
                if ne > 0 {
                    a[(ne - 1) * dim + (ne - 1)] += gm;
                }
                let ic_eq = ic - go * vce - gm * vbe;
                stamp_i(rhs, nc, ne, ic_eq);
            }
            _ => {}
        }
    }
}

fn solve_dc(
    spec: &BoardSpec,
    nets: &NetIndex,
    branch_idx: &[Option<usize>],
    dim: usize,
) -> Result<(Vec<f64>, usize), String> {
    let n_nodes = nets.num_nodes();
    let mut x = vec![0.0f64; dim];
    let mut iters = 0usize;

    for iter in 1..=80 {
        iters = iter;
        let mut a = vec![0.0f64; dim * dim];
        let mut rhs = vec![0.0f64; dim];

        // Gmin diagonal stabilization on all voltage nodes.
        for i in 0..n_nodes {
            a[i * dim + i] += 1e-12;
        }

        for (ci, comp) in spec.components.iter().enumerate() {
            match &comp.kind {
                CompKind::VSource { dc, .. } => {
                    let np = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    if let Some(b) = branch_idx[ci] {
                        stamp_vsource(&mut a, &mut rhs, dim, np, nn, b, *dc);
                    }
                }
                CompKind::ISource { dc } => {
                    let np = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    stamp_i(&mut rhs, np, nn, *dc);
                }
                CompKind::Resistor { ohms } => {
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    stamp_g(&mut a, dim, na, nb, 1.0 / ohms.max(1e-9));
                }
                CompKind::Capacitor { .. } => {
                    // Open circuit at DC (tiny leakage for floating node safety).
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    stamp_g(&mut a, dim, na, nb, 1e-12);
                }
                CompKind::Inductor { .. } => {
                    // Short circuit (0.05 ohm ESR) at DC via branch variable: V(a) - V(b) - R_esr * I = 0
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    if let Some(b) = branch_idx[ci] {
                        stamp_vsource(&mut a, &mut rhs, dim, na, nb, b, 0.0);
                        a[b * dim + b] -= 0.05; // 50 mOhm realistic DCR
                    }
                }
                _ => {}
            }
        }

        stamp_nonlinear_devices(spec, nets, branch_idx, &x, &mut a, &mut rhs, dim);

        let x_next = solve_linear_f64(&mut a, &mut rhs, dim)?;
        let mut max_delta = 0.0f64;
        for i in 0..dim {
            let mut step = x_next[i] - x[i];
            if i < n_nodes {
                // Damping keeps Newton-Raphson globally convergent across steep PN junctions.
                step = step.clamp(-0.6, 0.6);
            }
            max_delta = max_delta.max(step.abs());
            x[i] += step;
        }
        if max_delta < 1e-8 && iter >= 2 {
            break;
        }
    }
    Ok((x, iters))
}

#[allow(clippy::too_many_arguments)]
fn solve_tran(
    spec: &BoardSpec,
    nets: &NetIndex,
    branch_idx: &[Option<usize>],
    dim: usize,
    dc_x: &[f64],
    dt: f64,
    stop: f64,
    comp_metrics: &mut BTreeMap<String, CompMetrics>,
    net_peak_current: &mut BTreeMap<String, f64>,
    net_sq_sum: &mut BTreeMap<String, f64>,
) -> Result<TranTrace, String> {
    let n_nodes = nets.num_nodes();
    let steps = ((stop / dt.max(1e-9)).ceil() as usize).clamp(10, 4000);
    let actual_dt = stop / steps as f64;

    let mut times = Vec::with_capacity(steps + 1);
    let mut traces: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for name in &nets.names {
        traces.insert(name.clone(), Vec::with_capacity(steps + 1));
    }

    // Start from 0V for dynamic pulse/step startup visualization if any source is Pulse, else DC bias.
    let has_pulse = spec.components.iter().any(|c| {
        matches!(
            c.kind,
            CompKind::VSource {
                wave: crate::dsl::Waveform::Pulse { .. },
                ..
            }
        )
    });
    let mut x_prev = if has_pulse {
        vec![0.0f64; dim]
    } else {
        dc_x.to_vec()
    };

    for step in 0..=steps {
        let t = step as f64 * actual_dt;
        let mut x = x_prev.clone();

        for iter in 1..=25 {
            let mut a = vec![0.0f64; dim * dim];
            let mut rhs = vec![0.0f64; dim];
            for i in 0..n_nodes {
                a[i * dim + i] += 1e-12;
            }

            for (ci, comp) in spec.components.iter().enumerate() {
                match &comp.kind {
                    CompKind::VSource { wave, .. } => {
                        let np = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                        let nn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                        if let Some(b) = branch_idx[ci] {
                            stamp_vsource(&mut a, &mut rhs, dim, np, nn, b, wave.eval_at(t));
                        }
                    }
                    CompKind::ISource { dc } => {
                        let np = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                        let nn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                        stamp_i(&mut rhs, np, nn, *dc);
                    }
                    CompKind::Resistor { ohms } => {
                        let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                        let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                        stamp_g(&mut a, dim, na, nb, 1.0 / ohms.max(1e-9));
                    }
                    CompKind::Capacitor { farads } => {
                        // Backward-Euler companion model: G_eq = C/dt, I_eq = -G_eq * V_prev
                        let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                        let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                        let g_eq = farads / actual_dt;
                        let v_prev = node_v(&x_prev, na) - node_v(&x_prev, nb);
                        stamp_g(&mut a, dim, na, nb, g_eq);
                        stamp_i(&mut rhs, na, nb, -g_eq * v_prev);
                    }
                    CompKind::Inductor { henries } => {
                        // Backward-Euler branch equation: V(a) - V(b) - (L/dt + R_esr)*I = -(L/dt)*I_prev
                        let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                        let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                        if let Some(b) = branch_idx[ci] {
                            let r_eq = henries / actual_dt;
                            let i_prev = x_prev[b];
                            stamp_vsource(&mut a, &mut rhs, dim, na, nb, b, -r_eq * i_prev);
                            a[b * dim + b] -= r_eq + 0.05;
                        }
                    }
                    _ => {}
                }
            }

            stamp_nonlinear_devices(spec, nets, branch_idx, &x, &mut a, &mut rhs, dim);
            let x_next = solve_linear_f64(&mut a, &mut rhs, dim)?;
            let mut max_d = 0.0f64;
            for i in 0..dim {
                let mut d = x_next[i] - x[i];
                if i < n_nodes {
                    d = d.clamp(-0.8, 0.8);
                }
                max_d = max_d.max(d.abs());
                x[i] += d;
            }
            if max_d < 1e-6 && iter >= 2 {
                break;
            }
        }

        times.push(t);
        for (i, name) in nets.names.iter().enumerate() {
            if let Some(vec) = traces.get_mut(name) {
                vec.push(x[i]);
            }
        }
        accumulate_comp_metrics(
            spec,
            nets,
            branch_idx,
            &x,
            Some((&x_prev, actual_dt)),
            comp_metrics,
            net_peak_current,
            Some(net_sq_sum),
            false,
        );
        x_prev = x;
    }

    let mut vmin = BTreeMap::new();
    let mut vmax = BTreeMap::new();
    let mut vpp = BTreeMap::new();
    for (name, ys) in &traces {
        // Measure steady-state ripple on the second half of the trace if enough samples exist.
        let tail = if ys.len() > 16 {
            &ys[ys.len() / 2..]
        } else {
            ys.as_slice()
        };
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for &v in tail {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        vmin.insert(name.clone(), lo);
        vmax.insert(name.clone(), hi);
        vpp.insert(name.clone(), (hi - lo).max(0.0));
    }

    Ok(TranTrace {
        times,
        nets: traces,
        vmin,
        vmax,
        vpp,
    })
}

#[allow(clippy::too_many_arguments)]
fn solve_ac(
    spec: &BoardSpec,
    nets: &NetIndex,
    branch_idx: &[Option<usize>],
    dim: usize,
    dc_x: &[f64],
    start_hz: f64,
    stop_hz: f64,
    points: usize,
) -> Result<AcSweep, String> {
    let n_nodes = nets.num_nodes();
    let mut freqs_hz = Vec::with_capacity(points);
    let mut mag_db: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut phase_deg: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for name in &nets.names {
        mag_db.insert(name.clone(), Vec::with_capacity(points));
        phase_deg.insert(name.clone(), Vec::with_capacity(points));
    }

    let log_start = start_hz.max(1.0).ln();
    let log_stop = stop_hz.max(start_hz * 2.0).ln();

    for k in 0..points {
        let frac = if points > 1 {
            k as f64 / (points - 1) as f64
        } else {
            0.0
        };
        let freq = (log_start + frac * (log_stop - log_start)).exp();
        let omega = 2.0 * std::f64::consts::PI * freq;
        freqs_hz.push(freq);

        let mut a = vec![C64::ZERO; dim * dim];
        let mut rhs = vec![C64::ZERO; dim];
        for i in 0..n_nodes {
            a[i * dim + i] = a[i * dim + i].c_add(C64::new(1e-12, 0.0));
        }

        let stamp_cg = |mat: &mut [C64], n1: usize, n2: usize, y: C64| {
            if n1 > 0 {
                mat[(n1 - 1) * dim + (n1 - 1)] = mat[(n1 - 1) * dim + (n1 - 1)].c_add(y);
            }
            if n2 > 0 {
                mat[(n2 - 1) * dim + (n2 - 1)] = mat[(n2 - 1) * dim + (n2 - 1)].c_add(y);
            }
            if n1 > 0 && n2 > 0 {
                mat[(n1 - 1) * dim + (n2 - 1)] = mat[(n1 - 1) * dim + (n2 - 1)].c_sub(y);
                mat[(n2 - 1) * dim + (n1 - 1)] = mat[(n2 - 1) * dim + (n1 - 1)].c_sub(y);
            }
        };

        for (ci, comp) in spec.components.iter().enumerate() {
            match &comp.kind {
                CompKind::VSource { ac_mag, .. } => {
                    let np = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    if let Some(b) = branch_idx[ci] {
                        if np > 0 {
                            a[(np - 1) * dim + b] = a[(np - 1) * dim + b].c_add(C64::ONE);
                            a[b * dim + (np - 1)] = a[b * dim + (np - 1)].c_add(C64::ONE);
                        }
                        if nn > 0 {
                            a[(nn - 1) * dim + b] = a[(nn - 1) * dim + b].c_sub(C64::ONE);
                            a[b * dim + (nn - 1)] = a[b * dim + (nn - 1)].c_sub(C64::ONE);
                        }
                        let mag = if *ac_mag > 0.0 { *ac_mag } else { 1.0 };
                        rhs[b] = rhs[b].c_add(C64::new(mag, 0.0));
                    }
                }
                CompKind::Resistor { ohms } => {
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    stamp_cg(&mut a, na, nb, C64::new(1.0 / ohms.max(1e-9), 0.0));
                }
                CompKind::Capacitor { farads } => {
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    stamp_cg(&mut a, na, nb, C64::new(0.0, omega * farads));
                }
                CompKind::Inductor { henries } => {
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    if let Some(b) = branch_idx[ci] {
                        if na > 0 {
                            a[(na - 1) * dim + b] = a[(na - 1) * dim + b].c_add(C64::ONE);
                            a[b * dim + (na - 1)] = a[b * dim + (na - 1)].c_add(C64::ONE);
                        }
                        if nb > 0 {
                            a[(nb - 1) * dim + b] = a[(nb - 1) * dim + b].c_sub(C64::ONE);
                            a[b * dim + (nb - 1)] = a[b * dim + (nb - 1)].c_sub(C64::ONE);
                        }
                        a[b * dim + b] = a[b * dim + b].c_sub(C64::new(0.05, omega * henries));
                    }
                }
                CompKind::Diode {
                    is_sat, n_ideal, ..
                }
                | CompKind::Led {
                    is_sat, n_ideal, ..
                } => {
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nk = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                    let vd = node_v(dc_x, na) - node_v(dc_x, nk);
                    let (_, gd) = diode_iv_g(vd, *is_sat, *n_ideal);
                    stamp_cg(&mut a, na, nk, C64::new(gd, 0.0));
                }
                CompKind::OpAmp { gain } => {
                    let n_out = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let n_inn = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                    let n_inp = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                    stamp_cg(&mut a, n_inp, n_inn, C64::new(1e-9, 0.0));
                    if let Some(b) = branch_idx[ci] {
                        if n_out > 0 {
                            a[(n_out - 1) * dim + b] = a[(n_out - 1) * dim + b].c_add(C64::ONE);
                            a[b * dim + (n_out - 1)] = a[b * dim + (n_out - 1)].c_add(C64::ONE);
                        }
                        if n_inp > 0 {
                            a[b * dim + (n_inp - 1)] =
                                a[b * dim + (n_inp - 1)].c_sub(C64::new(*gain, 0.0));
                        }
                        if n_inn > 0 {
                            a[b * dim + (n_inn - 1)] =
                                a[b * dim + (n_inn - 1)].c_add(C64::new(*gain, 0.0));
                        }
                    }
                }
                CompKind::Ldo { .. } => {
                    let no = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                    let ng = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or("GND"));
                    if let Some(b) = branch_idx[ci] {
                        if no > 0 {
                            a[(no - 1) * dim + b] = a[(no - 1) * dim + b].c_add(C64::ONE);
                            a[b * dim + (no - 1)] = a[b * dim + (no - 1)].c_add(C64::ONE);
                        }
                        if ng > 0 {
                            a[(ng - 1) * dim + b] = a[(ng - 1) * dim + b].c_sub(C64::ONE);
                            a[b * dim + (ng - 1)] = a[b * dim + (ng - 1)].c_sub(C64::ONE);
                        }
                    }
                }
                _ => {}
            }
        }

        let x = solve_linear_c64(&mut a, &mut rhs, dim)?;
        for (i, name) in nets.names.iter().enumerate() {
            let db = 20.0 * x[i].abs().max(1e-12).log10();
            let ph = x[i].phase_deg();
            if let Some(v) = mag_db.get_mut(name) {
                v.push(db);
            }
            if let Some(v) = phase_deg.get_mut(name) {
                v.push(ph);
            }
        }
    }

    // Compute exact log-interpolated -3.01 dB cutoff frequency relative to passband DC gain.
    let mut cutoff_hz = BTreeMap::new();
    for (name, mags) in &mag_db {
        if mags.len() < 2 {
            continue;
        }
        let passband = mags[0];
        let target = passband - 3.0103;
        for i in 1..mags.len() {
            if mags[i - 1] >= target && mags[i] <= target {
                let span = (mags[i - 1] - mags[i]).max(1e-9);
                let frac = (mags[i - 1] - target) / span;
                let lf = freqs_hz[i - 1].ln() + frac * (freqs_hz[i].ln() - freqs_hz[i - 1].ln());
                cutoff_hz.insert(name.clone(), lf.exp());
                break;
            }
        }
    }

    Ok(AcSweep {
        freqs_hz,
        mag_db,
        phase_deg,
        cutoff_hz,
    })
}

#[allow(clippy::too_many_arguments)]
fn accumulate_comp_metrics(
    spec: &BoardSpec,
    nets: &NetIndex,
    branch_idx: &[Option<usize>],
    x: &[f64],
    tran_prev: Option<(&[f64], f64)>,
    out: &mut BTreeMap<String, CompMetrics>,
    net_peak_current: &mut BTreeMap<String, f64>,
    net_sq_sum: Option<&mut BTreeMap<String, f64>>,
    is_dc: bool,
) {
    let mut step_net_max: BTreeMap<String, f64> = BTreeMap::new();
    for (ci, comp) in spec.components.iter().enumerate() {
        let (i_val, p_val) = match &comp.kind {
            CompKind::Resistor { ohms } => {
                let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let v = node_v(x, na) - node_v(x, nb);
                let i = v / ohms.max(1e-9);
                (i.abs(), (v * i).abs())
            }
            CompKind::Capacitor { farads } => {
                if let Some((xp, dt)) = tran_prev {
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    let dv = (node_v(x, na) - node_v(x, nb)) - (node_v(xp, na) - node_v(xp, nb));
                    ((farads * dv / dt).abs(), 0.0)
                } else {
                    (0.0, 0.0)
                }
            }
            CompKind::Diode {
                is_sat, n_ideal, ..
            }
            | CompKind::Led {
                is_sat, n_ideal, ..
            } => {
                let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let nk = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or(""));
                let vd = node_v(x, na) - node_v(x, nk);
                let (id, _) = diode_iv_g(vd, *is_sat, *n_ideal);
                (id.abs(), (vd * id).abs())
            }
            CompKind::VSource { .. } | CompKind::Inductor { .. } | CompKind::Ldo { .. } => {
                if let Some(b) = branch_idx[ci] {
                    let i = x[b].abs();
                    let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                    let nb = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                    let v = (node_v(x, na) - node_v(x, nb)).abs();
                    (i, i * v)
                } else {
                    (0.0, 0.0)
                }
            }
            CompKind::ISource { dc } => (dc.abs(), 0.0),
            CompKind::MosfetN { vth, kp } => {
                let ng = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let ns = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let nd = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                let vgs = node_v(x, ng) - node_v(x, ns);
                let vds = (node_v(x, nd) - node_v(x, ns)).max(0.0);
                let ids = if vgs <= *vth {
                    0.0
                } else {
                    let vov = vgs - vth;
                    if vds < vov {
                        kp * (vov * vds - 0.5 * vds * vds)
                    } else {
                        0.5 * kp * vov * vov
                    }
                };
                (ids.abs(), (ids * vds).abs())
            }
            CompKind::Zener {
                vz,
                is_sat,
                n_ideal,
                ..
            } => {
                let na = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let nk = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let vd = node_v(x, na) - node_v(x, nk);
                let (id_fwd, _) = diode_iv_g(vd, *is_sat, *n_ideal);
                let v_rev = -vd;
                let vt_z = 0.045;
                let v_lin = vz + 0.12;
                let id_rev = if v_rev <= v_lin {
                    1e-3 * ((v_rev - vz) / vt_z).clamp(-40.0, 20.0).exp()
                } else {
                    let iz0 = 1e-3 * ((v_lin - vz) / vt_z).exp();
                    let g_lin = (iz0 / vt_z).min(0.20);
                    iz0 + (v_rev - v_lin) * g_lin
                };
                let i = (id_fwd - id_rev).abs();
                (i, i * vd.abs())
            }
            CompKind::BjtNpn {
                beta,
                vbe_on,
                vce_sat,
            } => {
                let nb = nets.node(comp.pins.first().map(|s| s.as_str()).unwrap_or(""));
                let ne = nets.node(comp.pins.get(1).map(|s| s.as_str()).unwrap_or("GND"));
                let nc = nets.node(comp.pins.get(2).map(|s| s.as_str()).unwrap_or(""));
                let vbe = node_v(x, nb) - node_v(x, ne);
                let vce = node_v(x, nc) - node_v(x, ne);
                let is_be = 1e-12 * (-(vbe_on - 0.65) / 0.026).exp().clamp(0.05, 20.0);
                let (ib, _) = diode_iv_g(vbe, is_be, 1.05);
                let sat = if vce <= 0.0 {
                    0.0
                } else {
                    (vce / (*vce_sat * 2.0)).clamp(0.0, 1.0)
                };
                let ic = beta * ib * sat;
                (ic.abs(), (ic * vce.abs() + ib * vbe.abs()).abs())
            }
            _ => (0.0, 0.0),
        };

        let entry = out.entry(comp.id.clone()).or_insert_with(|| CompMetrics {
            id: comp.id.clone(),
            i_dc: 0.0,
            i_peak: 0.0,
            p_dc: 0.0,
            p_peak: 0.0,
        });
        if is_dc {
            entry.i_dc = i_val;
            entry.p_dc = p_val;
        }
        entry.i_peak = entry.i_peak.max(i_val);
        entry.p_peak = entry.p_peak.max(p_val);

        for net in &comp.pins {
            if !net.is_empty() && net != "GND" {
                let cur = net_peak_current.entry(net.clone()).or_insert(0.0);
                if i_val > *cur {
                    *cur = i_val;
                }
                let sm = step_net_max.entry(net.clone()).or_insert(0.0);
                if i_val > *sm {
                    *sm = i_val;
                }
            }
        }
    }
    if let Some(sq_map) = net_sq_sum {
        for (net, i_step) in step_net_max {
            *sq_map.entry(net).or_insert(0.0) += i_step * i_step;
        }
    }
}

fn solve_linear_f64(a: &mut [f64], b: &mut [f64], n: usize) -> Result<Vec<f64>, String> {
    for k in 0..n {
        let mut pivot = k;
        let mut best = a[k * n + k].abs();
        for r in (k + 1)..n {
            let v = a[r * n + k].abs();
            if v > best {
                best = v;
                pivot = r;
            }
        }
        if best < 1e-18 {
            return Err(
                "singular circuit matrix (check for floating nodes or shorted voltage sources)"
                    .to_string(),
            );
        }
        if pivot != k {
            for c in k..n {
                a.swap(k * n + c, pivot * n + c);
            }
            b.swap(k, pivot);
        }
        let diag = a[k * n + k];
        for r in (k + 1)..n {
            let factor = a[r * n + k] / diag;
            if factor == 0.0 {
                continue;
            }
            a[r * n + k] = 0.0;
            for c in (k + 1)..n {
                a[r * n + c] -= factor * a[k * n + c];
            }
            b[r] -= factor * b[k];
        }
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for c in (i + 1)..n {
            s -= a[i * n + c] * x[c];
        }
        x[i] = s / a[i * n + i];
    }
    Ok(x)
}

fn solve_linear_c64(a: &mut [C64], b: &mut [C64], n: usize) -> Result<Vec<C64>, String> {
    for k in 0..n {
        let mut pivot = k;
        let mut best = a[k * n + k].norm2();
        for r in (k + 1)..n {
            let v = a[r * n + k].norm2();
            if v > best {
                best = v;
                pivot = r;
            }
        }
        if best < 1e-36 {
            return Err("singular AC circuit matrix".to_string());
        }
        if pivot != k {
            for c in k..n {
                a.swap(k * n + c, pivot * n + c);
            }
            b.swap(k, pivot);
        }
        let diag = a[k * n + k];
        for r in (k + 1)..n {
            let factor = a[r * n + k].c_div(diag);
            if factor.norm2() == 0.0 {
                continue;
            }
            a[r * n + k] = C64::ZERO;
            for c in (k + 1)..n {
                let prod = factor.c_mul(a[k * n + c]);
                a[r * n + c] = a[r * n + c].c_sub(prod);
            }
            let bp = factor.c_mul(b[k]);
            b[r] = b[r].c_sub(bp);
        }
    }
    let mut x = vec![C64::ZERO; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for c in (i + 1)..n {
            s = s.c_sub(a[i * n + c].c_mul(x[c]));
        }
        x[i] = s.c_div(a[i * n + i]);
    }
    Ok(x)
}
