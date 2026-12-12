//! Walk areas and pathfinding.
//!
//! Walkable space is the union of all enabled [`WalkArea`]s, each a polygon
//! with optional holes, in room pixel coordinates. Areas that touch or overlap
//! form one connected region. Actors are points (their feet) and never block
//! each other.
//!
//! Paths are found on a visibility graph whose nodes are the corners where a
//! shortest path can bend: concave corners of outer polygons, convex corners
//! of holes and the points where edges of different polygons meet. Each node
//! is nudged half a pixel into the walkable side. A segment is walkable if it
//! stays inside the union, which is decided exactly by splitting the segment
//! at every edge crossing and testing each piece's midpoint. A* (Euclidean
//! heuristic) then searches the graph.

use crate::gfx::Point;
use serde::{Deserialize, Serialize};

fn yes() -> bool {
    true
}

/// A walkable polygon with holes, as stored in room files.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WalkArea {
    #[serde(default)]
    pub id: String,
    pub outer: Vec<Point>,
    #[serde(default)]
    pub holes: Vec<Vec<Point>>,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footsteps: Option<String>,
}

type V = (f64, f64);

/// Distance within which a point counts as lying on a boundary (and therefore inside).
const EPS: f64 = 1e-3;
/// How far graph nodes and adjusted points are moved into the walkable area.
const NUDGE: f64 = 0.5;
/// Distance below which the actor is considered to have arrived.
const ARRIVE: f64 = 0.5;
/// Number of probe directions used to find the walkable side of a corner.
const PROBES: usize = 32;
/// Tolerance for segment parameters when collecting intersections.
const TOL: f64 = 1e-7;

fn add(a: V, b: V) -> V {
    (a.0 + b.0, a.1 + b.1)
}
fn sub(a: V, b: V) -> V {
    (a.0 - b.0, a.1 - b.1)
}
fn mul(a: V, s: f64) -> V {
    (a.0 * s, a.1 * s)
}
fn dot(a: V, b: V) -> f64 {
    a.0 * b.0 + a.1 * b.1
}
fn cross(a: V, b: V) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn len(a: V) -> f64 {
    a.0.hypot(a.1)
}
fn dist(a: V, b: V) -> f64 {
    len(sub(a, b))
}
fn lerp(a: V, b: V, t: f64) -> V {
    add(a, mul(sub(b, a), t))
}
fn normalize(a: V) -> Option<V> {
    let l = len(a);
    (l > 1e-9).then(|| mul(a, 1.0 / l))
}

fn closest_on_segment(p: V, a: V, b: V) -> V {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    if l2 <= 0.0 {
        return a;
    }
    lerp(a, b, (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0))
}

fn ring_edges(r: &[V]) -> impl Iterator<Item = (V, V)> + '_ {
    (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()]))
}

fn signed_area(r: &[V]) -> f64 {
    ring_edges(r).map(|(a, b)| cross(a, b)).sum::<f64>() * 0.5
}

/// Converts and cleans a ring. Outer rings get positive, holes negative
/// orientation, so that the walkable side is always left of each edge.
fn clean_ring(pts: &[Point], outer: bool) -> Option<Vec<V>> {
    let mut r: Vec<V> = Vec::with_capacity(pts.len());
    for p in pts {
        let v = (p.0 as f64, p.1 as f64);
        if r.last() != Some(&v) {
            r.push(v);
        }
    }
    while r.len() > 1 && r.first() == r.last() {
        r.pop();
    }
    if r.len() < 3 {
        return None;
    }
    let a = signed_area(&r);
    if a.abs() < 1e-9 {
        return None;
    }
    if (a > 0.0) != outer {
        r.reverse();
    }
    Some(r)
}

/// Pushes the parameters `t` on segment `a`–`b` where it meets segment
/// `c`–`d` (crossings, touches, collinear overlaps and near-contacts of `c`).
/// Extra parameters are harmless; missing ones are not.
fn segment_hits(a: V, b: V, c: V, d: V, out: &mut Vec<f64>) {
    let r = sub(b, a);
    let s = sub(d, c);
    let qp = sub(c, a);
    let (rl, sl) = (len(r), len(s));
    if rl < 1e-12 || sl < 1e-12 {
        return;
    }
    let rr = rl * rl;
    let denom = cross(r, s);
    if denom.abs() > 1e-12 * rl * sl {
        let t = cross(qp, s) / denom;
        let u = cross(qp, r) / denom;
        if (-TOL..=1.0 + TOL).contains(&t) && (-TOL..=1.0 + TOL).contains(&u) {
            out.push(t.clamp(0.0, 1.0));
        }
    } else if (cross(qp, r) / rl).abs() < EPS {
        let t0 = dot(qp, r) / rr;
        let t1 = dot(sub(d, a), r) / rr;
        let lo = t0.min(t1).max(0.0);
        let hi = t0.max(t1).min(1.0);
        if lo <= hi {
            out.push(lo);
            out.push(hi);
        }
        return;
    }
    // Vertex `c` lying (almost) on the segment: catches grazing contacts where
    // the intersection parameters above are numerically unreliable.
    if (cross(qp, r) / rl).abs() < 10.0 * EPS {
        let t = dot(qp, r) / rr;
        if (0.0..=1.0).contains(&t) {
            out.push(t);
        }
    }
}

struct Area {
    /// `rings[0]` is the outer ring, the rest are holes. Empty if degenerate.
    rings: Vec<Vec<V>>,
    min: V,
    max: V,
}

impl Area {
    fn new(a: &WalkArea) -> Area {
        let mut rings = Vec::new();
        if let Some(outer) = clean_ring(&a.outer, true) {
            rings.push(outer);
            rings.extend(a.holes.iter().filter_map(|h| clean_ring(h, false)));
        }
        let mut min = (f64::INFINITY, f64::INFINITY);
        let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in rings.iter().flatten() {
            min = (min.0.min(p.0), min.1.min(p.1));
            max = (max.0.max(p.0), max.1.max(p.1));
        }
        Area { rings, min, max }
    }

    fn contains(&self, p: V) -> bool {
        if self.rings.is_empty()
            || p.0 < self.min.0 - EPS
            || p.1 < self.min.1 - EPS
            || p.0 > self.max.0 + EPS
            || p.1 > self.max.1 + EPS
        {
            return false;
        }
        // One pass per ring: boundary proximity and even-odd parity together.
        let mut inside = false;
        for (k, ring) in self.rings.iter().enumerate() {
            let mut odd = false;
            let mut a = ring[ring.len() - 1];
            for &b in ring {
                if p.0 >= a.0.min(b.0) - EPS
                    && p.0 <= a.0.max(b.0) + EPS
                    && p.1 >= a.1.min(b.1) - EPS
                    && p.1 <= a.1.max(b.1) + EPS
                {
                    let d = sub(p, closest_on_segment(p, a, b));
                    if dot(d, d) <= EPS * EPS {
                        return true;
                    }
                }
                if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                    odd = !odd;
                }
                a = b;
            }
            if k == 0 {
                inside = odd;
            } else if odd {
                inside = false;
            }
        }
        inside
    }
}

struct Edge {
    a: V,
    b: V,
    ring: usize,
}

/// Navigation data built from the enabled walk areas of a room.
pub struct WalkMesh {
    areas: Vec<Area>,
    edges: Vec<Edge>,
    /// Connected component id per area.
    comp: Vec<usize>,
    /// Visibility graph nodes (already nudged into the walkable area).
    nodes: Vec<V>,
    adj: Vec<Vec<(usize, f64)>>,
}

/// What a failed search could reach, to fall back on the closest reachable point.
struct Reach {
    prev: Vec<usize>,
    reached: Vec<bool>,
}

impl WalkMesh {
    /// Builds the mesh from all enabled areas (disabled areas are ignored;
    /// area indices refer to the list of enabled areas).
    pub fn new(areas: &[WalkArea]) -> WalkMesh {
        let areas: Vec<Area> = areas.iter().filter(|a| a.enabled).map(Area::new).collect();
        let mut edges = Vec::new();
        let mut ring_id = 0;
        for area in &areas {
            for ring in &area.rings {
                edges.extend(ring_edges(ring).map(|(a, b)| Edge { a, b, ring: ring_id }));
                ring_id += 1;
            }
        }
        let mut mesh = WalkMesh { comp: Vec::new(), areas, edges, nodes: Vec::new(), adj: Vec::new() };
        mesh.comp = mesh.components();
        mesh.nodes = mesh.build_nodes();
        mesh.adj = mesh.build_graph();
        mesh
    }

    /// Returns true if there is no walkable area at all.
    pub fn is_empty(&self) -> bool {
        self.areas.iter().all(|a| a.rings.is_empty())
    }

    /// Returns whether the point is walkable (boundaries count as inside).
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.contains_v((x as f64, y as f64))
    }

    /// Returns the index (into the enabled areas) of the first area containing the point.
    pub fn area_at(&self, x: f32, y: f32) -> Option<usize> {
        self.area_at_v((x as f64, y as f64))
    }

    /// Returns the nearest walkable point: the point itself if it is walkable,
    /// otherwise a point just inside the closest boundary. Returns the input if
    /// the mesh is empty.
    pub fn nearest(&self, x: f32, y: f32) -> (f32, f32) {
        let p = (x as f64, y as f64);
        if self.is_empty() || self.contains_v(p) {
            return (x, y);
        }
        let n = self.nearest_where(p, &|_| true);
        (n.0 as f32, n.1 as f32)
    }

    /// Finds a path and returns its waypoints, excluding the start and ending
    /// with the (possibly adjusted) target.
    ///
    /// An unwalkable target is replaced by the nearest walkable point; an
    /// unwalkable start is moved to its nearest walkable point, which becomes
    /// the first waypoint. If the target cannot be reached, the path leads to
    /// the reachable point closest to it. Returns an empty path if already
    /// there or if the mesh is empty.
    pub fn find_path(&self, from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
        if self.is_empty() {
            return Vec::new();
        }
        let from = (from.0 as f64, from.1 as f64);
        let to = (to.0 as f64, to.1 as f64);
        let all = |_: usize| true;
        let adjusted = !self.contains_v(from);
        let start = if adjusted { self.nearest_where(from, &all) } else { from };
        let target = if self.contains_v(to) { to } else { self.nearest_where(to, &all) };

        let mut path = match self.search(start, target) {
            Ok(path) => path,
            Err(reach) => {
                let alt = self.area_at_v(start).map(|ai| {
                    let c = self.comp[ai];
                    self.nearest_where(to, &|i| self.comp[i] == c)
                });
                match alt.map(|alt| self.search(start, alt)) {
                    Some(Ok(path)) => path,
                    _ => self.closest_reached(&reach, start, to),
                }
            }
        };
        if adjusted && dist(from, start) > 1e-6 {
            path.insert(0, start);
        }
        path.into_iter().map(|p| (p.0 as f32, p.1 as f32)).collect()
    }

    fn contains_v(&self, p: V) -> bool {
        self.areas.iter().any(|a| a.contains(p))
    }

    fn contains_where(&self, p: V, filter: &dyn Fn(usize) -> bool) -> bool {
        self.areas.iter().enumerate().any(|(i, a)| filter(i) && a.contains(p))
    }

    fn area_at_v(&self, p: V) -> Option<usize> {
        self.areas.iter().position(|a| a.contains(p))
    }

    /// Probes a small circle around `p`; returns how many probes are walkable
    /// and the sum of their directions (pointing into the walkable side).
    fn probe(&self, p: V, filter: &dyn Fn(usize) -> bool) -> (usize, V) {
        let mut count = 0;
        let mut sum = (0.0, 0.0);
        for k in 0..PROBES {
            let ang = (k as f64 + 0.5) * std::f64::consts::TAU / PROBES as f64;
            let d = (ang.cos(), ang.sin());
            if self.contains_where(add(p, mul(d, NUDGE)), filter) {
                count += 1;
                sum = add(sum, d);
            }
        }
        (count, sum)
    }

    /// Moves `p` slightly in direction `dir` if that point is walkable.
    fn nudge_dir(&self, p: V, dir: V, filter: &dyn Fn(usize) -> bool) -> Option<V> {
        let dir = normalize(dir)?;
        [NUDGE, 0.3, 0.15].into_iter().map(|r| add(p, mul(dir, r))).find(|&q| self.contains_where(q, filter))
    }

    /// Nearest point to `q` on the boundary of the areas accepted by `filter`,
    /// moved slightly inside.
    fn nearest_where(&self, q: V, filter: &dyn Fn(usize) -> bool) -> V {
        let mut cands: Vec<(f64, V)> = Vec::new();
        for (i, area) in self.areas.iter().enumerate() {
            if !filter(i) {
                continue;
            }
            for ring in &area.rings {
                for (a, b) in ring_edges(ring) {
                    let c = closest_on_segment(q, a, b);
                    cands.push((dist(q, c), c));
                }
            }
        }
        cands.sort_by(|x, y| x.0.total_cmp(&y.0));
        let Some(&(_, c)) = cands.iter().find(|(_, c)| self.contains_where(*c, filter)).or(cands.first())
        else {
            return q;
        };
        if let Some(n) = self.nudge_dir(c, sub(c, q), filter) {
            return n;
        }
        let (count, sum) = self.probe(c, filter);
        if count > 0
            && let Some(n) = self.nudge_dir(c, sum, filter)
        {
            return n;
        }
        c
    }

    /// Connected components of areas (areas touching or overlapping are connected).
    fn components(&self) -> Vec<usize> {
        let n = self.areas.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        let mut buf = Vec::new();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.areas[i], &self.areas[j]);
                if a.rings.is_empty() || b.rings.is_empty() {
                    continue;
                }
                let touch = a.contains(a.rings[0][0]) && b.contains(a.rings[0][0])
                    || b.contains(b.rings[0][0]) && a.contains(b.rings[0][0])
                    || a.rings.iter().flat_map(|r| ring_edges(r)).any(|(p, q)| {
                        b.rings.iter().flat_map(|r| ring_edges(r)).any(|(r, s)| {
                            buf.clear();
                            segment_hits(p, q, r, s, &mut buf);
                            !buf.is_empty()
                        })
                    });
                if touch {
                    let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                    parent[ri] = rj;
                }
            }
        }
        (0..n).map(|i| find(&mut parent, i)).collect()
    }

    /// Collects the corners where paths may bend and nudges them inside.
    fn build_nodes(&self) -> Vec<V> {
        let mut cands: Vec<V> = Vec::new();
        // Reflex corners as seen from the walkable side (left of each edge).
        for ring in self.areas.iter().flat_map(|a| &a.rings) {
            let n = ring.len();
            for i in 0..n {
                let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
                if cross(sub(b, a), sub(c, b)) < -1e-9 {
                    cands.push(b);
                }
            }
        }
        // Points where edges of different rings meet (corners of the union).
        let mut buf = Vec::new();
        for (i, e) in self.edges.iter().enumerate() {
            for f in &self.edges[i + 1..] {
                if e.ring == f.ring
                    || e.a.0.max(e.b.0) < f.a.0.min(f.b.0) - EPS
                    || f.a.0.max(f.b.0) < e.a.0.min(e.b.0) - EPS
                    || e.a.1.max(e.b.1) < f.a.1.min(f.b.1) - EPS
                    || f.a.1.max(f.b.1) < e.a.1.min(e.b.1) - EPS
                {
                    continue;
                }
                buf.clear();
                segment_hits(e.a, e.b, f.a, f.b, &mut buf);
                cands.extend(buf.iter().map(|&t| lerp(e.a, e.b, t)));
            }
        }
        let mut uniq: Vec<V> = Vec::new();
        for c in cands {
            if !uniq.iter().any(|&u| dist(u, c) < 1e-6) {
                uniq.push(c);
            }
        }
        let all = |_: usize| true;
        uniq.into_iter()
            .filter_map(|p| {
                let (count, sum) = self.probe(p, &all);
                // Not on the boundary of the union: useless as a bend point.
                if count == 0 || count == PROBES {
                    return None;
                }
                Some(self.nudge_dir(p, sum, &all).unwrap_or(p))
            })
            .collect()
    }

    fn build_graph(&self) -> Vec<Vec<(usize, f64)>> {
        let n = self.nodes.len();
        let mut adj = vec![Vec::new(); n];
        let mut buf = Vec::new();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (self.nodes[i], self.nodes[j]);
                if self.visible(a, b, &mut buf) {
                    let d = dist(a, b);
                    adj[i].push((j, d));
                    adj[j].push((i, d));
                }
            }
        }
        adj
    }

    /// Returns whether the segment `a`–`b` stays inside the walkable union.
    /// The segment is split at every edge contact; between those the
    /// inside/outside state cannot change, so testing each midpoint is exact.
    fn visible(&self, a: V, b: V, buf: &mut Vec<f64>) -> bool {
        let l = dist(a, b);
        if l < 1e-9 {
            return self.contains_v(a);
        }
        let (lo, hi) = ((a.0.min(b.0) - EPS, a.1.min(b.1) - EPS), (a.0.max(b.0) + EPS, a.1.max(b.1) + EPS));
        buf.clear();
        buf.push(0.0);
        buf.push(1.0);
        for e in &self.edges {
            if e.a.0.max(e.b.0) < lo.0
                || e.a.0.min(e.b.0) > hi.0
                || e.a.1.max(e.b.1) < lo.1
                || e.a.1.min(e.b.1) > hi.1
            {
                continue;
            }
            segment_hits(a, b, e.a, e.b, buf);
        }
        buf.sort_by(f64::total_cmp);
        buf.windows(2)
            .filter(|w| (w[1] - w[0]) * l > 1e-6)
            .all(|w| self.contains_v(lerp(a, b, (w[0] + w[1]) * 0.5)))
    }

    /// A* from `start` to `goal` over the visibility graph. Node indices:
    /// `0..n` graph nodes, `n` start, `n + 1` goal.
    fn search(&self, start: V, goal: V) -> Result<Vec<V>, Reach> {
        if dist(start, goal) < ARRIVE {
            return Ok(Vec::new());
        }
        let mut buf = Vec::new();
        if self.visible(start, goal, &mut buf) {
            return Ok(vec![goal]);
        }
        let n = self.nodes.len();
        let (s, g) = (n, n + 1);
        let start_vis: Vec<bool> = self.nodes.iter().map(|&p| self.visible(start, p, &mut buf)).collect();
        let pos = |i: usize| {
            if i == s {
                start
            } else if i == g {
                goal
            } else {
                self.nodes[i]
            }
        };

        let mut cost = vec![f64::INFINITY; n + 2];
        let mut prev = vec![usize::MAX; n + 2];
        let mut closed = vec![false; n + 2];
        cost[s] = 0.0;
        loop {
            let mut best = None;
            let mut best_f = f64::INFINITY;
            for i in 0..n + 2 {
                if !closed[i] && cost[i].is_finite() {
                    let f = cost[i] + dist(pos(i), goal);
                    if f < best_f {
                        best_f = f;
                        best = Some(i);
                    }
                }
            }
            let Some(u) = best else { break };
            if u == g {
                let mut path = Vec::new();
                let mut i = g;
                while i != s {
                    path.push(pos(i));
                    i = prev[i];
                }
                path.reverse();
                return Ok(path);
            }
            closed[u] = true;
            let mut relax = |v: usize, w: f64| {
                if cost[u] + w < cost[v] {
                    cost[v] = cost[u] + w;
                    prev[v] = u;
                }
            };
            if u == s {
                for (i, _) in start_vis.iter().enumerate().filter(|(_, v)| **v) {
                    relax(i, dist(start, self.nodes[i]));
                }
            } else {
                for &(v, w) in &self.adj[u] {
                    relax(v, w);
                }
                // Goal visibility is only needed for expanded nodes.
                if self.visible(self.nodes[u], goal, &mut buf) {
                    relax(g, dist(self.nodes[u], goal));
                }
            }
        }
        Err(Reach { prev, reached: closed })
    }

    /// Path to the reached node (or the start) closest to `toward`.
    fn closest_reached(&self, reach: &Reach, start: V, toward: V) -> Vec<V> {
        let n = self.nodes.len();
        let pos = |i: usize| if i == n { start } else { self.nodes[i] };
        let best = (0..=n)
            .filter(|&i| reach.reached[i])
            .min_by(|&i, &j| dist(pos(i), toward).total_cmp(&dist(pos(j), toward)))
            .unwrap_or(n);
        let mut path = Vec::new();
        let mut i = best;
        while i != n {
            path.push(pos(i));
            i = reach.prev[i];
        }
        path.reverse();
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<Point> {
        vec![Point(x0, y0), Point(x1, y0), Point(x1, y1), Point(x0, y1)]
    }

    fn area(outer: Vec<Point>) -> WalkArea {
        WalkArea { outer, enabled: true, ..Default::default() }
    }

    fn close(a: (f32, f32), b: (f32, f32), tol: f32) -> bool {
        (a.0 - b.0).hypot(a.1 - b.1) <= tol
    }

    /// Asserts that every segment of the path (starting at `from`) stays walkable,
    /// sampling every pixel.
    fn assert_walkable(mesh: &WalkMesh, from: (f32, f32), path: &[(f32, f32)]) {
        let mut prev = from;
        for &p in path {
            let l = (p.0 - prev.0).hypot(p.1 - prev.1);
            let steps = l.ceil().max(1.0) as usize;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let q = (prev.0 + (p.0 - prev.0) * t, prev.1 + (p.1 - prev.1) * t);
                assert!(
                    mesh.contains(q.0, q.1),
                    "{q:?} on segment {prev:?} -> {p:?} not walkable; path {path:?}"
                );
            }
            prev = p;
        }
    }

    fn path_len(from: (f32, f32), path: &[(f32, f32)]) -> f32 {
        let mut prev = from;
        let mut sum = 0.0;
        for &p in path {
            sum += (p.0 - prev.0).hypot(p.1 - prev.1);
            prev = p;
        }
        sum
    }

    #[test]
    fn straight_line_in_convex_area() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 200, 100))]);
        let path = mesh.find_path((10.0, 10.0), (190.0, 90.0));
        assert_eq!(path, vec![(190.0, 90.0)]);
    }

    #[test]
    fn path_around_hole() {
        let mut a = area(rect(0, 0, 200, 100));
        a.holes.push(rect(80, 20, 120, 80));
        let mesh = WalkMesh::new(&[a]);
        assert!(!mesh.contains(100.0, 50.0));
        let from = (10.0, 50.0);
        let path = mesh.find_path(from, (190.0, 50.0));
        assert!(path.len() >= 3, "{path:?}");
        assert_eq!(*path.last().unwrap(), (190.0, 50.0));
        assert_walkable(&mesh, from, &path);
        for &(x, y) in &path {
            assert!(!(x > 80.0 && x < 120.0 && y > 20.0 && y < 80.0));
        }
        assert!(path_len(from, &path) > 190.0);
        // optimal path goes around one side of the hole: 2 * hypot(70, 30) + 40
        assert!(path_len(from, &path) < 2.0 * 70f32.hypot(30.0) + 40.0 + 3.0);
    }

    #[test]
    fn concave_u_shape() {
        let outer = vec![
            Point(0, 0),
            Point(300, 0),
            Point(300, 200),
            Point(200, 200),
            Point(200, 50),
            Point(100, 50),
            Point(100, 200),
            Point(0, 200),
        ];
        let mesh = WalkMesh::new(&[area(outer)]);
        assert!(!mesh.contains(150.0, 150.0));
        let from = (50.0, 150.0);
        let path = mesh.find_path(from, (250.0, 150.0));
        assert_eq!(path.len(), 3, "{path:?}");
        assert!(close(path[0], (100.0, 50.0), 1.0), "{path:?}");
        assert!(close(path[1], (200.0, 50.0), 1.0), "{path:?}");
        assert_walkable(&mesh, from, &path);
        // and back
        let back = mesh.find_path((250.0, 150.0), from);
        assert_walkable(&mesh, (250.0, 150.0), &back);
        assert_eq!(*back.last().unwrap(), from);
    }

    #[test]
    fn target_outside_goes_to_nearest() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 100, 100))]);
        let n = mesh.nearest(150.0, 50.0);
        assert!(close(n, (100.0, 50.0), 0.6) && mesh.contains(n.0, n.1), "{n:?}");
        assert_eq!(mesh.nearest(50.0, 50.0), (50.0, 50.0));
        let path = mesh.find_path((50.0, 50.0), (150.0, 50.0));
        assert_eq!(path.len(), 1);
        assert!(close(path[0], (100.0, 50.0), 0.6), "{path:?}");
        assert_walkable(&mesh, (50.0, 50.0), &path);
        // around a corner
        let n = mesh.nearest(-10.0, -10.0);
        assert!(close(n, (0.0, 0.0), 0.6) && mesh.contains(n.0, n.1), "{n:?}");
    }

    #[test]
    fn start_outside() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 100, 100))]);
        let path = mesh.find_path((-20.0, 50.0), (50.0, 50.0));
        assert_eq!(path.len(), 2, "{path:?}");
        assert!(close(path[0], (0.0, 50.0), 0.6), "{path:?}");
        assert_eq!(path[1], (50.0, 50.0));
        assert_walkable(&mesh, path[0], &path[1..]);
    }

    #[test]
    fn disconnected_areas_go_to_closest_reachable_point() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 100, 100)), area(rect(200, 0, 300, 100))]);
        let path = mesh.find_path((50.0, 50.0), (250.0, 30.0));
        let last = *path.last().unwrap();
        assert!(close(last, (100.0, 30.0), 0.6), "{path:?}");
        assert_walkable(&mesh, (50.0, 50.0), &path);
        assert_eq!(mesh.area_at(last.0, last.1), Some(0));

        // disconnected with an obstacle in between: still ends at the closest point
        let mut a = area(rect(0, 0, 100, 100));
        a.holes.push(rect(60, 10, 80, 90));
        let mesh = WalkMesh::new(&[a, area(rect(200, 0, 300, 100))]);
        let path = mesh.find_path((10.0, 50.0), (250.0, 50.0));
        assert!(close(*path.last().unwrap(), (100.0, 50.0), 0.6), "{path:?}");
        assert_walkable(&mesh, (10.0, 50.0), &path);
    }

    #[test]
    fn adjacent_rectangles_are_connected() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 100, 100)), area(rect(100, 0, 200, 100))]);
        assert!(mesh.contains(100.0, 50.0));
        let path = mesh.find_path((50.0, 50.0), (150.0, 50.0));
        assert_eq!(path, vec![(150.0, 50.0)]);
        // shifted second rectangle sharing part of an edge: needs a bend
        let mesh = WalkMesh::new(&[area(rect(0, 0, 100, 100)), area(rect(100, 60, 200, 200))]);
        let path = mesh.find_path((10.0, 10.0), (120.0, 190.0));
        assert_eq!(*path.last().unwrap(), (120.0, 190.0));
        assert_eq!(path.len(), 2, "{path:?}");
        assert!(close(path[0], (100.0, 100.0), 1.0), "{path:?}");
        assert_walkable(&mesh, (10.0, 10.0), &path);
    }

    #[test]
    fn overlapping_areas_form_l_shape() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 200, 50)), area(rect(150, 0, 200, 240))]);
        let from = (10.0, 25.0);
        let path = mesh.find_path(from, (175.0, 230.0));
        assert_eq!(path.len(), 2, "{path:?}");
        assert!(close(path[0], (150.0, 50.0), 1.0), "{path:?}");
        assert_walkable(&mesh, from, &path);
    }

    #[test]
    fn disabled_area_ignored() {
        let mut b = area(rect(200, 0, 300, 100));
        b.enabled = false;
        let mesh = WalkMesh::new(&[b, area(rect(0, 0, 100, 100))]);
        assert!(!mesh.contains(250.0, 50.0));
        assert_eq!(mesh.area_at(50.0, 50.0), Some(0));
        let path = mesh.find_path((50.0, 50.0), (250.0, 50.0));
        assert!(close(*path.last().unwrap(), (100.0, 50.0), 0.6), "{path:?}");

        let mut only = area(rect(0, 0, 10, 10));
        only.enabled = false;
        let mesh = WalkMesh::new(&[only]);
        assert!(mesh.is_empty());
        assert_eq!(mesh.nearest(5.0, 5.0), (5.0, 5.0));
        assert!(mesh.find_path((1.0, 1.0), (5.0, 5.0)).is_empty());
    }

    #[test]
    fn start_equals_target() {
        let mesh = WalkMesh::new(&[area(rect(0, 0, 100, 100))]);
        assert!(mesh.find_path((50.0, 50.0), (50.0, 50.0)).is_empty());
        assert!(mesh.find_path((50.0, 50.0), (50.2, 50.1)).is_empty());
    }

    #[test]
    fn degenerate_input() {
        let mut a = area(vec![Point(0, 0), Point(10, 10)]);
        a.holes.push(vec![Point(1, 1)]);
        let mut b = area(rect(0, 0, 100, 100));
        b.holes.push(vec![Point(5, 5), Point(6, 6)]);
        b.holes.push(vec![]);
        let mesh = WalkMesh::new(&[a, b, area(vec![Point(0, 0), Point(5, 0), Point(10, 0)])]);
        assert!(!mesh.is_empty());
        assert_eq!(mesh.area_at(50.0, 50.0), Some(1));
        assert_eq!(mesh.find_path((5.5, 5.5), (90.0, 90.0)), vec![(90.0, 90.0)]);
        assert!(WalkMesh::new(&[]).is_empty());
    }

    #[test]
    fn start_and_target_on_edges() {
        let mut a = area(rect(0, 0, 200, 100));
        a.holes.push(rect(80, 0, 120, 60)); // hole touching the outer edge
        let mesh = WalkMesh::new(&[a]);
        assert!(mesh.contains(0.0, 50.0) && mesh.contains(200.0, 0.0) && mesh.contains(80.0, 30.0));
        for (from, to) in [
            ((0.0, 0.0), (200.0, 0.0)),
            ((80.0, 30.0), (120.0, 30.0)),
            ((50.0, 0.0), (150.0, 100.0)),
            ((0.0, 100.0), (200.0, 0.0)),
        ] {
            let path = mesh.find_path(from, to);
            assert_eq!(*path.last().unwrap(), to, "{from:?} -> {to:?}: {path:?}");
            assert_walkable(&mesh, from, &path);
        }
    }

    #[test]
    fn random_queries_in_complex_room() {
        let outer = vec![
            Point(0, 100),
            Point(100, 60),
            Point(250, 60),
            Point(300, 0),
            Point(340, 0),
            Point(360, 60),
            Point(640, 60),
            Point(640, 240),
            Point(400, 240),
            Point(400, 150),
            Point(360, 150),
            Point(360, 240),
            Point(0, 240),
        ];
        let mut a = area(outer);
        a.holes.push(rect(50, 120, 90, 200));
        a.holes.push(vec![Point(150, 100), Point(200, 180), Point(120, 200)]);
        a.holes.push(rect(450, 90, 500, 130));
        a.holes.push(rect(500, 130, 560, 200)); // touches previous hole at a corner
        let b = area(rect(560, 20, 620, 70)); // overlaps the outer
        let mesh = WalkMesh::new(&[a, b]);
        let mut seed = 12345u32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 8) % n) as f32
        };
        let start_time = std::time::Instant::now();
        let mut count = 0;
        while count < 300 {
            let from = (rnd(640), rnd(240));
            let to = (rnd(640), rnd(240));
            if !mesh.contains(from.0, from.1) {
                continue;
            }
            count += 1;
            let path = mesh.find_path(from, to);
            assert_walkable(&mesh, from, &path);
            if mesh.contains(to.0, to.1) {
                if !close(from, to, 0.5) {
                    assert_eq!(*path.last().unwrap(), to, "{from:?} -> {to:?}: {path:?}");
                }
            } else {
                let last = *path.last().unwrap();
                assert!(close(last, mesh.nearest(to.0, to.1), 0.01), "{from:?} -> {to:?}: {path:?}");
            }
        }
        let per_query = start_time.elapsed().as_secs_f64() * 1000.0 / count as f64;
        eprintln!("{} nodes, {per_query:.3} ms per query (incl. checks)", mesh.nodes.len());
    }
}
