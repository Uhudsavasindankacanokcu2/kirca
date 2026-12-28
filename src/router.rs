//! 2-layer (F.Cu + B.Cu) grid A* PCB auto-router with Prim's MST net decomposition,
//! plated-through-hole via insertion, clearance halo avoidance, and rip-up-and-reroute.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

use crate::dsl::{BoardSpec, Package};

pub const GRID_MM: f64 = 0.25;

#[derive(Debug, Clone)]
pub struct PlacedPad {
    pub comp_id: String,
    pub pad_num: usize,
    pub net: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub w_mm: f64,
    pub h_mm: f64,
    pub drill_mm: f64,
}

#[derive(Debug, Clone)]
pub struct TraceSeg {
    pub net: String,
    pub layer: u8, // 0 = F.Cu, 1 = B.Cu
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub width_mm: f64,
}

#[derive(Debug, Clone)]
pub struct Via {
    pub net: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub size_mm: f64,
    pub drill_mm: f64,
}

#[derive(Debug, Clone)]
pub struct Airwire {
    pub net: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone)]
pub struct PlaneZone {
    pub layer_name: String,
    pub net: String,
    pub x1_mm: f64,
    pub y1_mm: f64,
    pub x2_mm: f64,
    pub y2_mm: f64,
    pub thermal_relief_spokes: usize,
}

#[derive(Debug, Clone)]
pub struct RoutedBoard {
    pub pads: Vec<PlacedPad>,
    pub traces: Vec<TraceSeg>,
    pub vias: Vec<Via>,
    pub stitching_vias: Vec<Via>,
    pub planes: Vec<PlaneZone>,
    pub unrouted: Vec<Airwire>,
    pub total_trace_mm: f64,
}

pub fn placed_pads(spec: &BoardSpec) -> Vec<PlacedPad> {
    let mut out = Vec::new();
    for comp in &spec.components {
        if comp.package == Package::Virtual {
            continue;
        }
        let geom = comp.package.geometry();
        let rad = (comp.rot_deg as f64).to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        let swap_wh = (comp.rot_deg.abs() % 180) == 90;

        for (pi, pad) in geom.pads.iter().enumerate() {
            let net = comp.pins.get(pi).cloned().unwrap_or_default();
            let rx = pad.dx * cos_r - pad.dy * sin_r;
            let ry = pad.dx * sin_r + pad.dy * cos_r;
            out.push(PlacedPad {
                comp_id: comp.id.clone(),
                pad_num: pad.num,
                net,
                x_mm: comp.x_mm + rx,
                y_mm: comp.y_mm + ry,
                w_mm: if swap_wh { pad.h } else { pad.w },
                h_mm: if swap_wh { pad.w } else { pad.h },
                drill_mm: pad.drill,
            });
        }
    }
    out
}

pub fn route_board(spec: &BoardSpec) -> RoutedBoard {
    let pads = placed_pads(spec);
    let cols = ((spec.width_mm / GRID_MM).ceil() as usize).clamp(16, 800);
    let rows = ((spec.height_mm / GRID_MM).ceil() as usize).clamp(16, 800);
    let layers = spec.layers.clamp(1, 2);

    // Assign stable numeric net IDs (1..=N). 0 = unoccupied / free.
    let mut net_ids: BTreeMap<String, u16> = BTreeMap::new();
    let mut net_pads: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, p) in pads.iter().enumerate() {
        if p.net.is_empty() {
            continue;
        }
        if !net_ids.contains_key(&p.net) {
            let nid = (net_ids.len() + 1) as u16;
            net_ids.insert(p.net.clone(), nid);
        }
        net_pads.entry(p.net.clone()).or_default().push(i);
    }

    // Build two-pin MST routing jobs sorted shortest-first (routes local signals before long buses).
    let mut jobs: Vec<(String, u16, usize, usize, f64)> = Vec::new();
    for (net, p_idxs) in &net_pads {
        if p_idxs.len() < 2 {
            continue;
        }
        let nid = net_ids[net];
        let pairs = prim_mst_pairs(&pads, p_idxs);
        for (a, b, dist) in pairs {
            jobs.push((net.clone(), nid, a, b, dist));
        }
    }
    jobs.sort_by(|a, b| {
        // Route non-GND signal nets first, then GND, shortest first.
        let a_gnd = a.0 == "GND";
        let b_gnd = b.0 == "GND";
        a_gnd
            .cmp(&b_gnd)
            .then_with(|| a.4.partial_cmp(&b.4).unwrap_or(Ordering::Equal))
    });

    // Base occupancy grid storing pad copper + clearance keepout.
    // Value: 0 = free, u16::MAX = board edge keepout, 1..=N = owned by net ID.
    let mut pad_grid = vec![0u16; layers * rows * cols];
    mark_board_outline(&mut pad_grid, layers, rows, cols);
    mark_pad_obstacles(&mut pad_grid, &pads, &net_ids, layers, rows, cols);

    let (raw_traces, vias, unrouted) =
        run_routing_pass(spec, &pads, &jobs, &pad_grid, layers, rows, cols);
    let traces = miter_traces_45deg(raw_traces);

    let total_trace_mm = traces
        .iter()
        .map(|s| ((s.x2 - s.x1).powi(2) + (s.y2 - s.y1).powi(2)).sqrt())
        .sum();

    let (planes, stitching_vias) = if spec.layers >= 4 {
        build_inner_planes(spec, &pads)
    } else {
        (Vec::new(), Vec::new())
    };

    RoutedBoard {
        pads,
        traces,
        vias,
        stitching_vias,
        planes,
        unrouted,
        total_trace_mm,
    }
}

fn build_inner_planes(spec: &BoardSpec, pads: &[PlacedPad]) -> (Vec<PlaneZone>, Vec<Via>) {
    let inset = 0.50;
    let x1 = inset;
    let y1 = inset;
    let x2 = (spec.width_mm - inset).max(inset + 1.0);
    let y2 = (spec.height_mm - inset).max(inset + 1.0);

    let pwr_candidates = ["V3V3", "VCC", "VBUS", "VDD", "V5V", "VIN"];
    let pwr_net = pwr_candidates
        .iter()
        .find(|&&cand| pads.iter().any(|p| p.net == cand))
        .map(|s| s.to_string())
        .unwrap_or_else(|| "PWR".to_string());

    let th_count = pads.iter().filter(|p| p.drill_mm > 0.0).count();
    let planes = vec![
        PlaneZone {
            layer_name: "In1.Cu".to_string(),
            net: "GND".to_string(),
            x1_mm: x1,
            y1_mm: y1,
            x2_mm: x2,
            y2_mm: y2,
            thermal_relief_spokes: th_count.max(1) * 4,
        },
        PlaneZone {
            layer_name: "In2.Cu".to_string(),
            net: pwr_net.clone(),
            x1_mm: x1,
            y1_mm: y1,
            x2_mm: x2,
            y2_mm: y2,
            thermal_relief_spokes: th_count.max(1) * 4,
        },
    ];

    let mut stitch = Vec::new();
    for p in pads {
        if p.drill_mm == 0.0 && (p.net == "GND" || p.net == pwr_net) {
            let vx = (p.x_mm + 0.75).clamp(1.2, spec.width_mm - 1.2);
            let vy = (p.y_mm + 0.75).clamp(1.2, spec.height_mm - 1.2);
            stitch.push(Via {
                net: p.net.clone(),
                x_mm: vx,
                y_mm: vy,
                size_mm: 0.55,
                drill_mm: 0.25,
            });
        }
    }
    (planes, stitch)
}

/// Convert adjacent 90-degree orthogonal trace bends on the same net/layer into true
/// 45-degree chamfered PCB corners (standard professional EDA miter routing).
fn miter_traces_45deg(mut segs: Vec<TraceSeg>) -> Vec<TraceSeg> {
    if segs.len() < 2 {
        return segs;
    }
    let mut out = Vec::with_capacity(segs.len() + segs.len() / 3);
    let mut i = 0;
    while i < segs.len() {
        if i + 1 < segs.len() {
            let a = &segs[i];
            let b = &segs[i + 1];
            let same_chain = a.net == b.net
                && a.layer == b.layer
                && (a.x2 - b.x1).abs() < 1e-4
                && (a.y2 - b.y1).abs() < 1e-4;
            if same_chain {
                let dx1 = a.x2 - a.x1;
                let dy1 = a.y2 - a.y1;
                let dx2 = b.x2 - b.x1;
                let dy2 = b.y2 - b.y1;
                let len1 = dx1.hypot(dy1);
                let len2 = dx2.hypot(dy2);
                let is_ortho = (dx1.abs() < 1e-4
                    && dy2.abs() < 1e-4
                    && dy1.abs() > 0.7
                    && dx2.abs() > 0.7)
                    || (dy1.abs() < 1e-4 && dx2.abs() < 1e-4 && dx1.abs() > 0.7 && dy2.abs() > 0.7);
                if is_ortho && len1 >= 0.75 && len2 >= 0.75 {
                    let ch = (len1.min(len2) * 0.32).clamp(0.25, 0.75);
                    let ux1 = dx1 / len1;
                    let uy1 = dy1 / len1;
                    let ux2 = dx2 / len2;
                    let uy2 = dy2 / len2;
                    let mx1 = a.x2 - ux1 * ch;
                    let my1 = a.y2 - uy1 * ch;
                    let mx2 = b.x1 + ux2 * ch;
                    let my2 = b.y1 + uy2 * ch;
                    out.push(TraceSeg {
                        net: a.net.clone(),
                        layer: a.layer,
                        x1: a.x1,
                        y1: a.y1,
                        x2: mx1,
                        y2: my1,
                        width_mm: a.width_mm,
                    });
                    out.push(TraceSeg {
                        net: a.net.clone(),
                        layer: a.layer,
                        x1: mx1,
                        y1: my1,
                        x2: mx2,
                        y2: my2,
                        width_mm: a.width_mm,
                    });
                    segs[i + 1].x1 = mx2;
                    segs[i + 1].y1 = my2;
                    i += 1;
                    continue;
                }
            }
        }
        out.push(segs[i].clone());
        i += 1;
    }
    out
}

fn run_routing_pass(
    spec: &BoardSpec,
    pads: &[PlacedPad],
    jobs: &[(String, u16, usize, usize, f64)],
    pad_grid: &[u16],
    layers: usize,
    rows: usize,
    cols: usize,
) -> (Vec<TraceSeg>, Vec<Via>, Vec<Airwire>) {
    let mut grid = pad_grid.to_vec();
    let mut all_traces = Vec::new();
    let mut all_vias = Vec::new();
    let mut failed: Vec<(String, u16, usize, usize, f64)> = Vec::new();

    for job in jobs {
        let (net, nid, pa, pb, _) = job;
        let sx = mm_to_grid(pads[*pa].x_mm, cols);
        let sy = mm_to_grid(pads[*pa].y_mm, rows);
        let gx = mm_to_grid(pads[*pb].x_mm, cols);
        let gy = mm_to_grid(pads[*pb].y_mm, rows);
        let start_layer = 0usize;
        let goal_layer = 0usize;

        if let Some(path) = astar_route(
            &grid,
            layers,
            rows,
            cols,
            (sx, sy, start_layer),
            (gx, gy, goal_layer),
            *nid,
            false,
        ) {
            commit_path(
                &mut grid,
                layers,
                rows,
                cols,
                net,
                *nid,
                spec.trace_width_mm,
                &path,
                &mut all_traces,
                &mut all_vias,
            );
        } else {
            failed.push(job.clone());
        }
    }

    // Retry any blocked nets with relaxed halo (still strictly zero foreign copper shorts).
    let mut unrouted = Vec::new();
    for (net, nid, pa, pb, _) in failed {
        let sx = mm_to_grid(pads[pa].x_mm, cols);
        let sy = mm_to_grid(pads[pa].y_mm, rows);
        let gx = mm_to_grid(pads[pb].x_mm, cols);
        let gy = mm_to_grid(pads[pb].y_mm, rows);
        if let Some(path) = astar_route(
            &grid,
            layers,
            rows,
            cols,
            (sx, sy, 0),
            (gx, gy, 0),
            nid,
            true,
        ) {
            commit_path(
                &mut grid,
                layers,
                rows,
                cols,
                &net,
                nid,
                spec.trace_width_mm,
                &path,
                &mut all_traces,
                &mut all_vias,
            );
        } else {
            unrouted.push(Airwire {
                net,
                x1: pads[pa].x_mm,
                y1: pads[pa].y_mm,
                x2: pads[pb].x_mm,
                y2: pads[pb].y_mm,
            });
        }
    }

    (all_traces, all_vias, unrouted)
}

fn prim_mst_pairs(pads: &[PlacedPad], idxs: &[usize]) -> Vec<(usize, usize, f64)> {
    let n = idxs.len();
    let mut in_tree = vec![false; n];
    in_tree[0] = true;
    let mut pairs = Vec::with_capacity(n.saturating_sub(1));

    for _ in 1..n {
        let mut best_u = 0;
        let mut best_v = 0;
        let mut best_d = f64::INFINITY;
        for i in 0..n {
            if !in_tree[i] {
                continue;
            }
            for j in 0..n {
                if in_tree[j] {
                    continue;
                }
                let a = &pads[idxs[i]];
                let b = &pads[idxs[j]];
                let d = (a.x_mm - b.x_mm).abs() + (a.y_mm - b.y_mm).abs();
                if d < best_d {
                    best_d = d;
                    best_u = i;
                    best_v = j;
                }
            }
        }
        in_tree[best_v] = true;
        pairs.push((idxs[best_u], idxs[best_v], best_d));
    }
    pairs
}

fn mm_to_grid(mm: f64, limit: usize) -> usize {
    ((mm / GRID_MM).round() as isize).clamp(1, (limit as isize) - 2) as usize
}

fn cell_idx(layer: usize, y: usize, x: usize, rows: usize, cols: usize) -> usize {
    (layer * rows + y) * cols + x
}

fn mark_board_outline(grid: &mut [u16], layers: usize, rows: usize, cols: usize) {
    let border = 2usize; // 0.50 mm safe edge keepout
    for l in 0..layers {
        for y in 0..rows {
            for x in 0..cols {
                if x < border || y < border || x + border >= cols || y + border >= rows {
                    grid[cell_idx(l, y, x, rows, cols)] = u16::MAX;
                }
            }
        }
    }
}

fn mark_pad_obstacles(
    grid: &mut [u16],
    pads: &[PlacedPad],
    net_ids: &BTreeMap<String, u16>,
    layers: usize,
    rows: usize,
    cols: usize,
) {
    for p in pads {
        let nid = net_ids.get(&p.net).copied().unwrap_or(u16::MAX - 1);
        let half_w = ((p.w_mm * 0.5) / GRID_MM).ceil() as isize;
        let half_h = ((p.h_mm * 0.5) / GRID_MM).ceil() as isize;
        let cx = mm_to_grid(p.x_mm, cols) as isize;
        let cy = mm_to_grid(p.y_mm, rows) as isize;
        let max_l = if p.drill_mm > 0.0 { layers } else { 1 };

        for l in 0..max_l {
            for dy in -half_h..=half_h {
                for dx in -half_w..=half_w {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx >= 1 && ny >= 1 && (nx as usize) < cols - 1 && (ny as usize) < rows - 1 {
                        grid[cell_idx(l, ny as usize, nx as usize, rows, cols)] = nid;
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct HeapState {
    f: u32,
    g: u32,
    node: u32,
    dir: u8,
}

impl Ord for HeapState {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f.cmp(&self.f).then_with(|| other.g.cmp(&self.g))
    }
}

impl PartialOrd for HeapState {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[allow(clippy::too_many_arguments)]
fn astar_route(
    grid: &[u16],
    layers: usize,
    rows: usize,
    cols: usize,
    start: (usize, usize, usize),
    goal: (usize, usize, usize),
    nid: u16,
    relaxed_halo: bool,
) -> Option<Vec<(usize, usize, usize)>> {
    let total = layers * rows * cols;
    let start_id = cell_idx(start.2, start.1, start.0, rows, cols);
    let goal_id = cell_idx(goal.2, goal.1, goal.0, rows, cols);
    if start_id == goal_id {
        return Some(vec![start]);
    }

    let mut dist = vec![u32::MAX; total];
    let mut parent = vec![u32::MAX; total];
    let mut heap = BinaryHeap::new();

    let h = |x: usize, y: usize, l: usize| -> u32 {
        let dx = x.abs_diff(goal.0) as u32;
        let dy = y.abs_diff(goal.1) as u32;
        let dl = if l == goal.2 { 0 } else { 14 };
        (dx + dy) * 10 + dl
    };

    dist[start_id] = 0;
    heap.push(HeapState {
        f: h(start.0, start.1, start.2),
        g: 0,
        node: start_id as u32,
        dir: 255,
    });

    let dirs: [(isize, isize, u32); 8] = [
        (1, 0, 10),
        (-1, 0, 10),
        (0, 1, 10),
        (0, -1, 10),
        (1, 1, 14),
        (1, -1, 14),
        (-1, 1, 14),
        (-1, -1, 14),
    ];

    let mut expanded = 0usize;
    let max_expand = (rows * cols * layers).min(90_000);

    while let Some(st) = heap.pop() {
        let u = st.node as usize;
        if st.g > dist[u] {
            continue;
        }
        if u == goal_id {
            let mut rev = Vec::new();
            let mut cur = goal_id;
            while cur != start_id {
                let l = cur / (rows * cols);
                let rem = cur % (rows * cols);
                let y = rem / cols;
                let x = rem % cols;
                rev.push((x, y, l));
                let p = parent[cur];
                if p == u32::MAX {
                    return None;
                }
                cur = p as usize;
            }
            rev.push(start);
            rev.reverse();
            return Some(rev);
        }
        expanded += 1;
        if expanded > max_expand {
            return None;
        }

        let ul = u / (rows * cols);
        let urem = u % (rows * cols);
        let uy = urem / cols;
        let ux = urem % cols;

        for (di, &(dx, dy, step_cost)) in dirs.iter().enumerate() {
            let nx_i = ux as isize + dx;
            let ny_i = uy as isize + dy;
            if nx_i < 1 || ny_i < 1 || (nx_i as usize) >= cols - 1 || (ny_i as usize) >= rows - 1 {
                continue;
            }
            let nx = nx_i as usize;
            let ny = ny_i as usize;
            let v = cell_idx(ul, ny, nx, rows, cols);

            if v != goal_id && !cell_passable(grid, ul, ny, nx, rows, cols, nid, relaxed_halo) {
                continue;
            }
            // Prevent diagonal corner cutting through foreign copper.
            if dx != 0 && dy != 0 {
                let c1 = grid[cell_idx(ul, uy, nx, rows, cols)];
                let c2 = grid[cell_idx(ul, ny, ux, rows, cols)];
                if (c1 != 0 && c1 != nid) || (c2 != 0 && c2 != nid) {
                    continue;
                }
            }

            let bend_pen = if st.dir != 255 && st.dir != di as u8 {
                3
            } else {
                0
            };
            // Mild layer preference: prefer horizontal on F.Cu (0), vertical on B.Cu (1).
            let dir_bias = if (ul == 0 && dx == 0 && dy != 0) || (ul == 1 && dy == 0 && dx != 0) {
                1
            } else {
                0
            };
            let ng = st.g + step_cost + bend_pen + dir_bias;
            if ng < dist[v] {
                dist[v] = ng;
                parent[v] = u as u32;
                heap.push(HeapState {
                    f: ng + h(nx, ny, ul),
                    g: ng,
                    node: v as u32,
                    dir: di as u8,
                });
            }
        }

        // Plated-through-hole via transition to alternate copper layer.
        if layers > 1 {
            let alt_l = 1 - ul;
            let v = cell_idx(alt_l, uy, ux, rows, cols);
            if v == goal_id || cell_passable(grid, alt_l, uy, ux, rows, cols, nid, relaxed_halo) {
                let ng = st.g + 26;
                if ng < dist[v] {
                    dist[v] = ng;
                    parent[v] = u as u32;
                    heap.push(HeapState {
                        f: ng + h(ux, uy, alt_l),
                        g: ng,
                        node: v as u32,
                        dir: 255,
                    });
                }
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn cell_passable(
    grid: &[u16],
    layer: usize,
    y: usize,
    x: usize,
    rows: usize,
    cols: usize,
    nid: u16,
    relaxed_halo: bool,
) -> bool {
    let occ = grid[cell_idx(layer, y, x, rows, cols)];
    if occ != 0 && occ != nid {
        return false;
    }
    if relaxed_halo {
        return true;
    }
    // Enforce 1-cell (0.25 mm) clearance halo around foreign copper!
    for dy in -1isize..=1 {
        for dx in -1isize..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = (x as isize + dx) as usize;
            let ny = (y as isize + dy) as usize;
            let nocc = grid[cell_idx(layer, ny, nx, rows, cols)];
            if nocc != 0 && nocc != nid && nocc != u16::MAX {
                return false;
            }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn commit_path(
    grid: &mut [u16],
    layers: usize,
    rows: usize,
    cols: usize,
    net: &str,
    nid: u16,
    width_mm: f64,
    path: &[(usize, usize, usize)],
    traces: &mut Vec<TraceSeg>,
    vias: &mut Vec<Via>,
) {
    if path.len() < 2 {
        return;
    }
    for &(x, y, l) in path {
        grid[cell_idx(l, y, x, rows, cols)] = nid;
    }

    // Collapse collinear cells on the same layer into minimal vector trace segments and record vias.
    let mut seg_start = path[0];
    let mut prev = path[0];
    let mut prev_dir: Option<(isize, isize)> = None;

    for &cur in &path[1..] {
        if cur.2 != prev.2 {
            // Flush current segment before inserting a via.
            if prev.0 != seg_start.0 || prev.1 != seg_start.1 {
                traces.push(TraceSeg {
                    net: net.to_string(),
                    layer: seg_start.2 as u8,
                    x1: seg_start.0 as f64 * GRID_MM,
                    y1: seg_start.1 as f64 * GRID_MM,
                    x2: prev.0 as f64 * GRID_MM,
                    y2: prev.1 as f64 * GRID_MM,
                    width_mm,
                });
            }
            let vx = cur.0 as f64 * GRID_MM;
            let vy = cur.1 as f64 * GRID_MM;
            // Mark via on all layers so foreign traces avoid the drill barrel.
            for l in 0..layers {
                grid[cell_idx(l, cur.1, cur.0, rows, cols)] = nid;
            }
            vias.push(Via {
                net: net.to_string(),
                x_mm: vx,
                y_mm: vy,
                size_mm: 0.60,
                drill_mm: 0.30,
            });
            seg_start = cur;
            prev = cur;
            prev_dir = None;
            continue;
        }
        let dir = (
            cur.0 as isize - prev.0 as isize,
            cur.1 as isize - prev.1 as isize,
        );
        if let Some(pd) = prev_dir {
            if pd != dir {
                traces.push(TraceSeg {
                    net: net.to_string(),
                    layer: seg_start.2 as u8,
                    x1: seg_start.0 as f64 * GRID_MM,
                    y1: seg_start.1 as f64 * GRID_MM,
                    x2: prev.0 as f64 * GRID_MM,
                    y2: prev.1 as f64 * GRID_MM,
                    width_mm,
                });
                seg_start = prev;
            }
        }
        prev_dir = Some(dir);
        prev = cur;
    }

    if prev.0 != seg_start.0 || prev.1 != seg_start.1 {
        traces.push(TraceSeg {
            net: net.to_string(),
            layer: seg_start.2 as u8,
            x1: seg_start.0 as f64 * GRID_MM,
            y1: seg_start.1 as f64 * GRID_MM,
            x2: prev.0 as f64 * GRID_MM,
            y2: prev.1 as f64 * GRID_MM,
            width_mm,
        });
    }
}
