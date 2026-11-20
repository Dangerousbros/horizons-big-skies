//! Grid tools for the continents map: a seeded random source, smooth lattice noise, distance transforms and the
//! filters (Gaussian, box, minimum) the map is made with. Square grids, row-major (z rows of x).

/// SplitMix64: small, fast and the same on every platform.
#[derive(Clone, Debug)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn uniform(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f64()
    }
    /// An integer in [a, b).
    pub fn int(&mut self, a: i64, b: i64) -> i64 {
        a + (self.next_u64() % (b - a) as u64) as i64
    }
    /// Standard normal (Box-Muller).
    pub fn normal(&mut self) -> f64 {
        let u = self.f64().max(1e-300);
        let v = self.f64();
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// A 64-bit mix of several values: seeds for tiles and fields.
pub fn mix(parts: &[u64]) -> u64 {
    let mut h = 0x243F_6A88_85A3_08D3u64;
    for &p in parts {
        h ^= p;
        h = h.wrapping_mul(0x1000_0000_01B3).rotate_left(29) ^ (h >> 17);
        let mut r = Rng(h);
        h = r.next_u64();
    }
    h
}

/// Split independent rows without letting simultaneous tiles each use the whole machine.
pub fn rows<T: Send>(values: &mut [T], width: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    use std::sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    };

    static WORKERS: AtomicUsize = AtomicUsize::new(0);
    static LIMIT: OnceLock<usize> = OnceLock::new();
    let limit = *LIMIT.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()) / 2);
    let height = values.len() / width;
    let extra = limit.max(1).saturating_sub(1).min(height.saturating_sub(1));
    let previous = WORKERS
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
            Some(used + extra.min(limit.saturating_sub(used)))
        })
        .unwrap();
    let taken = extra.min(limit.saturating_sub(previous));
    if taken == 0 {
        work(0, values);
        return;
    }
    struct Workers<'a>(&'a AtomicUsize, usize);
    impl Drop for Workers<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(self.1, Ordering::Relaxed);
        }
    }
    let _workers = Workers(&WORKERS, taken);
    let strip = height.div_ceil(taken + 1) * width;
    std::thread::scope(|scope| {
        let mut strips = values.chunks_mut(strip).enumerate();
        let (_, first) = strips.next().unwrap();
        for (i, rows) in strips {
            let work = &work;
            scope.spawn(move || work(i * strip, rows));
        }
        work(0, first);
    });
}

/// Catmull-Rom weights for a fraction `t`.
fn cubic(t: f64) -> [f64; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    [
        -0.5 * t3 + t2 - 0.5 * t,
        1.5 * t3 - 2.5 * t2 + 1.0,
        -1.5 * t3 + 2.0 * t2 + 0.5 * t,
        0.5 * t3 - 0.5 * t2,
    ]
}

/// A value of `grid` (side `n`) at fractional (z, x), Catmull-Rom between samples, clamped at the edges.
pub fn bicubic(grid: &[f32], n: usize, z: f64, x: f64) -> f64 {
    let (zf, xf) = (z.floor(), x.floor());
    let (wz, wx) = (cubic(z - zf), cubic(x - xf));
    let (zi, xi) = (zf as i64, xf as i64);
    let last = n as i64 - 1;
    let mut acc = 0.0;
    for a in 0..4 {
        let row = (zi - 1 + a as i64).clamp(0, last) as usize * n;
        let mut r = 0.0;
        for b in 0..4 {
            r += wx[b] * grid[row + (xi - 1 + b as i64).clamp(0, last) as usize] as f64;
        }
        acc += wz[a] * r;
    }
    acc
}

/// A value of `grid` at fractional (z, x), bilinear, clamped.
pub fn bilinear(grid: &[f32], n: usize, z: f64, x: f64) -> f64 {
    let last = (n - 1) as f64;
    let (z, x) = (z.clamp(0.0, last), x.clamp(0.0, last));
    let (z0, x0) = (z.floor() as usize, x.floor() as usize);
    let (z1, x1) = ((z0 + 1).min(n - 1), (x0 + 1).min(n - 1));
    let (fz, fx) = (z - z0 as f64, x - x0 as f64);
    let g = |i: usize, j: usize| grid[i * n + j] as f64;
    (g(z0, x0) * (1.0 - fx) + g(z0, x1) * fx) * (1.0 - fz) + (g(z1, x0) * (1.0 - fx) + g(z1, x1) * fx) * fz
}

/// Fractal lattice noise over an `n` x `n` map `world_km` across, features about `period_km` across: random
/// normals on a coarse lattice, cubic between them, octave on octave; scaled to -1..1.
pub fn smooth_noise(rng: &mut Rng, n: usize, world_km: f64, period_km: f64, octaves: u32, gain: f64) -> Vec<f64> {
    let mut total = vec![0.0; n * n];
    let (mut amp, mut norm, mut period) = (1.0, 0.0, period_km);
    for _ in 0..octaves {
        let cells = ((world_km / period).round() as usize + 3).max(2);
        let lattice: Vec<f32> = (0..cells * cells).map(|_| rng.normal() as f32).collect();
        let taps: Vec<_> = (0..n)
            .map(|i| {
                let at = 1.0 + i as f64 * (cells as f64 - 3.0) / (n as f64 - 1.0);
                let floor = at.floor();
                let weights = cubic(at - floor);
                let indices = std::array::from_fn::<_, 4, _>(|j| {
                    (floor as i64 - 1 + j as i64).clamp(0, cells as i64 - 1) as usize
                });
                (indices, weights)
            })
            .collect();
        rows(&mut total, n, |start, strip| {
            for (i, row) in strip.chunks_mut(n).enumerate() {
                let (iz, wz) = taps[start / n + i];
                for (value, &(ix, wx)) in row.iter_mut().zip(&taps) {
                    let mut acc = 0.0;
                    for a in 0..4 {
                        let mut r = 0.0;
                        for b in 0..4 {
                            r += wx[b] * lattice[iz[a] * cells + ix[b]] as f64;
                        }
                        acc += wz[a] * r;
                    }
                    *value += amp * acc;
                }
            }
        });
        norm += amp;
        amp *= gain;
        period /= 2.0;
    }
    let mut peak = 0.0f64;
    for v in &mut total {
        *v /= norm;
        peak = peak.max(v.abs());
    }
    for v in &mut total {
        *v /= peak + 1e-9;
    }
    total
}

/// Exact Euclidean distance (in cells) from each `true` cell to the nearest `false` one; 0 on `false` cells
/// (Felzenszwalb and Huttenlocher's two passes).
pub fn distance(mask: &[bool], n: usize) -> Vec<f64> {
    const INF: f64 = 1e20;
    let mut g = vec![0.0; n * n];
    for i in 0..n * n {
        g[i] = if mask[i] { INF } else { 0.0 };
    }
    let mut f = vec![0.0; n];
    let mut d = vec![0.0; n];
    let mut v = vec![0usize; n];
    let mut zb = vec![0.0; n + 1];
    let mut pass = |f: &[f64], d: &mut [f64]| {
        let sect =
            |q: usize, p: usize| ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * (q as f64 - p as f64));
        let mut k = 0usize;
        v[0] = 0;
        zb[0] = -INF;
        zb[1] = INF;
        for q in 1..n {
            let mut s = sect(q, v[k]);
            while s <= zb[k] {
                k -= 1;
                s = sect(q, v[k]);
            }
            k += 1;
            v[k] = q;
            zb[k] = s;
            zb[k + 1] = INF;
        }
        k = 0;
        for q in 0..n {
            while zb[k + 1] < q as f64 {
                k += 1;
            }
            let p = v[k];
            d[q] = (q as f64 - p as f64).powi(2) + f[p];
        }
    };
    // columns, then rows
    for j in 0..n {
        for i in 0..n {
            f[i] = g[i * n + j];
        }
        pass(&f, &mut d);
        for i in 0..n {
            g[i * n + j] = d[i];
        }
    }
    for i in 0..n {
        f.copy_from_slice(&g[i * n..(i + 1) * n]);
        pass(&f, &mut d);
        for j in 0..n {
            g[i * n + j] = d[j].sqrt();
        }
    }
    g
}

/// Reflect an index into 0..n, as scipy's "reflect" (d c b a | a b c d | d c b a).
fn reflect(i: i64, n: usize) -> usize {
    let n = n as i64;
    let mut i = i;
    loop {
        if i < 0 {
            i = -i - 1;
        } else if i >= n {
            i = 2 * n - i - 1;
        } else {
            return i as usize;
        }
    }
}

fn kernel(sigma: f64) -> Vec<f64> {
    let r = (4.0 * sigma + 0.5) as i64;
    let mut k: Vec<f64> = (-r..=r).map(|i| (-0.5 * (i as f64 / sigma).powi(2)).exp()).collect();
    let s: f64 = k.iter().sum();
    for v in &mut k {
        *v /= s;
    }
    k
}

/// One-dimensional convolution of a line with a symmetric kernel, reflecting at the ends.
fn convolve_line(src: &[f64], dst: &mut [f64], k: &[f64]) {
    let radius = k.len() / 2;
    for (i, out) in dst.iter_mut().enumerate() {
        let mut acc = 0.0;
        if i >= radius && i + (k.len() - radius) <= src.len() {
            for (&w, &v) in k.iter().zip(&src[i - radius..][..k.len()]) {
                acc += w * v;
            }
        } else {
            for (t, w) in k.iter().enumerate() {
                acc += w * src[reflect(i as i64 + t as i64 - radius as i64, src.len())];
            }
        }
        *out = acc;
    }
}

/// Convolution of a grid with a separable kernel along both axes.
fn separable(a: &[f64], n: usize, k: &[f64]) -> Vec<f64> {
    let mut horizontal = vec![0.0; n * n];
    rows(&mut horizontal, n, |start, strip| {
        for (i, out) in strip.chunks_mut(n).enumerate() {
            let at = start + i * n;
            convolve_line(&a[at..at + n], out, k);
        }
    });
    let mut out = vec![0.0; n * n];
    // Work across contiguous columns for each vertical tap, in the same order as the line pass.
    rows(&mut out, n, |start, strip| {
        for (i, out) in strip.chunks_mut(n).enumerate() {
            let z = (start / n + i) as i64;
            for (tap, &weight) in k.iter().enumerate() {
                let at = reflect(z + tap as i64 - (k.len() / 2) as i64, n) * n;
                for (out, &value) in out.iter_mut().zip(&horizontal[at..at + n]) {
                    *out += weight * value;
                }
            }
        }
    });
    out
}

pub fn gaussian(a: &[f64], n: usize, sigma: f64) -> Vec<f64> {
    separable(a, n, &kernel(sigma))
}

pub fn gaussian_line(a: &[f64], sigma: f64) -> Vec<f64> {
    let mut out = vec![0.0; a.len()];
    convolve_line(a, &mut out, &kernel(sigma));
    out
}

/// The mean over a `size` x `size` box.
pub fn box_mean(a: &[f64], n: usize, size: usize) -> Vec<f64> {
    separable(a, n, &vec![1.0 / size as f64; size])
}

/// The minimum over a `size` x `size` box (reflecting at the edges).
pub fn box_min(a: &[f64], n: usize, size: usize) -> Vec<f64> {
    let r = (size / 2) as i64;
    let line_min = |src: &[f64], dst: &mut [f64]| {
        for i in 0..src.len() {
            let mut m = f64::INFINITY;
            for t in -r..=r {
                m = m.min(src[reflect(i as i64 + t, src.len())]);
            }
            dst[i] = m;
        }
    };
    let mut out = vec![0.0; n * n];
    for i in 0..n {
        line_min(&a[i * n..(i + 1) * n], &mut out[i * n..(i + 1) * n]);
    }
    let mut line = vec![0.0; n];
    let mut res = vec![0.0; n];
    for j in 0..n {
        for i in 0..n {
            line[i] = out[i * n + j];
        }
        line_min(&line, &mut res);
        for i in 0..n {
            out[i * n + j] = res[i];
        }
    }
    out
}

/// Binary erosion and dilation with the four-neighbour cross; cells off the grid count as `false`.
pub fn dilate(m: &[bool], n: usize) -> Vec<bool> {
    let mut out = m.to_vec();
    for i in 0..n {
        for j in 0..n {
            if m[i * n + j] {
                continue;
            }
            let any = (i > 0 && m[(i - 1) * n + j])
                || (i + 1 < n && m[(i + 1) * n + j])
                || (j > 0 && m[i * n + j - 1])
                || (j + 1 < n && m[i * n + j + 1]);
            out[i * n + j] = any;
        }
    }
    out
}
pub fn erode(m: &[bool], n: usize) -> Vec<bool> {
    let mut out = m.to_vec();
    for i in 0..n {
        for j in 0..n {
            if !m[i * n + j] {
                continue;
            }
            let all = i > 0
                && m[(i - 1) * n + j]
                && i + 1 < n
                && m[(i + 1) * n + j]
                && j > 0
                && m[i * n + j - 1]
                && j + 1 < n
                && m[i * n + j + 1];
            out[i * n + j] = all;
        }
    }
    out
}

/// Central differences (one-sided at the edges), as numpy's gradient: (d/dz, d/dx) over `spacing`.
pub fn gradient(a: &[f64], n: usize, spacing: f64) -> (Vec<f64>, Vec<f64>) {
    let mut gz = vec![0.0; n * n];
    let mut gx = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            let c = i * n + j;
            gz[c] = if i == 0 {
                a[c + n] - a[c]
            } else if i == n - 1 {
                a[c] - a[c - n]
            } else {
                (a[c + n] - a[c - n]) / 2.0
            } / spacing;
            gx[c] = if j == 0 {
                a[c + 1] - a[c]
            } else if j == n - 1 {
                a[c] - a[c - 1]
            } else {
                (a[c + 1] - a[c - 1]) / 2.0
            } / spacing;
        }
    }
    (gz, gx)
}

/// The value at fraction `q` (0..1) of the sorted values, linearly between ranks (numpy's default percentile).
pub fn percentile(values: &mut [f64], q: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let at = q * (values.len() - 1) as f64;
    let lo = at.floor() as usize;
    let hi = (lo + 1).min(values.len() - 1);
    values[lo] + (values[hi] - values[lo]) * (at - lo as f64)
}

/// np.interp: piecewise linear through (xs, ys), clamped at the ends.
pub fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    for k in 1..xs.len() {
        if x <= xs[k] {
            let t = (x - xs[k - 1]) / (xs[k] - xs[k - 1]);
            return ys[k - 1] + t * (ys[k] - ys[k - 1]);
        }
    }
    ys[ys.len() - 1]
}

/// Smooth 2-D gradient noise at a point (about -1..1), for the fine detail laid over the map: a hashed lattice of
/// gradients, quintic between them.
pub fn perlin(seed: u64, x: f64, z: f64) -> f64 {
    let (xf, zf) = (x.floor(), z.floor());
    let (xi, zi) = (xf as i64, zf as i64);
    let (fx, fz) = (x - xf, z - zf);
    let grad = |i: i64, k: i64, dx: f64, dz: f64| {
        let h = mix(&[seed, i as u64, k as u64]);
        let a = (h >> 11) as f64 / (1u64 << 53) as f64 * std::f64::consts::TAU;
        a.cos() * dx + a.sin() * dz
    };
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fz));
    let a = grad(xi, zi, fx, fz) + u * (grad(xi + 1, zi, fx - 1.0, fz) - grad(xi, zi, fx, fz));
    let b = grad(xi, zi + 1, fx, fz - 1.0)
        + u * (grad(xi + 1, zi + 1, fx - 1.0, fz - 1.0) - grad(xi, zi + 1, fx, fz - 1.0));
    (a + v * (b - a)) * 1.414
}

/// Octaves of `perlin`, features about `period` across.
pub fn fbm(seed: u64, x: f64, z: f64, period: f64, octaves: u32) -> f64 {
    let (mut amp, mut norm, mut acc, mut f) = (1.0, 0.0, 0.0, 1.0 / period);
    for o in 0..octaves {
        acc += amp * perlin(seed.wrapping_add(o as u64 * 0x9E37), x * f, z * f);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    acc / norm
}

/// A rough profile of Ranges' generation work, kept only when `RANGES_PROF` is set: for each category, the calls and
/// their inclusive time (nested categories count inside their callers too). `prof_report` prints and clears it.
pub mod prof {
    use std::sync::atomic::{AtomicU64, Ordering};
    pub const NAMES: [&str; 14] = [
        "column", "field.slope", "field.strata", "field.snow", "field.cover", "biome", "stand", "land_cover",
        "rule.tree", "rule.stock", "rule.plant", "far_cell", "landform", "landform.site",
    ];
    static CALLS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
    static NANOS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
    pub fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("RANGES_PROF").is_ok())
    }
    /// Times `f` under category `k` (when on).
    #[inline]
    pub fn time<T>(k: usize, f: impl FnOnce() -> T) -> T {
        if !on() {
            return f();
        }
        let t = std::time::Instant::now();
        let v = f();
        NANOS[k].fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        CALLS[k].fetch_add(1, Ordering::Relaxed);
        v
    }
    pub fn report() -> String {
        let mut out = String::new();
        for (k, name) in NAMES.iter().enumerate() {
            let (n, t) = (CALLS[k].swap(0, Ordering::Relaxed), NANOS[k].swap(0, Ordering::Relaxed));
            if n > 0 {
                out += &format!("  {name:<14} {n:>11} calls {:>9.1} ms  ({:.0} ns each)\n", t as f64 / 1e6, t as f64 / n as f64);
            }
        }
        out
    }
}
