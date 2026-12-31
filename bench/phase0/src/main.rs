use std::hint::black_box;
use std::time::Instant;

fn xorshift(s: &mut u64) -> u64 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *s = x;
    x
}

fn gen_u64(n: usize) -> Vec<u64> {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    (0..n).map(|_| xorshift(&mut s)).collect()
}

fn gen_f64(n: usize, seed: u64, shift: f64) -> Vec<f64> {
    let mut s = seed;
    (0..n).map(|_| shift + (xorshift(&mut s) >> 11) as f64 / (1u64 << 53) as f64).collect()
}

fn gen_keys(n: usize, groups: u32) -> Vec<u32> {
    let mut s = 0xD1B5_4A32_D192_ED03u64;
    (0..n).map(|_| (xorshift(&mut s) % groups as u64) as u32).collect()
}

pub fn radix_sort_u64(v: &mut Vec<u64>) {
    let mut buf = vec![0u64; v.len()];
    radix_sort_u64_with(v, &mut buf);
}

pub fn radix_sort_u64_with(v: &mut Vec<u64>, buf: &mut Vec<u64>) {
    let n = v.len();
    for pass in 0..8 {
        let shift = pass * 8;
        let mut count = [0usize; 256];
        for &x in v.iter() {
            count[((x >> shift) & 0xFF) as usize] += 1;
        }
        if count.iter().any(|&c| c == n) {
            continue;
        }
        let mut sum = 0usize;
        for c in count.iter_mut() {
            let t = *c;
            *c = sum;
            sum += t;
        }
        for &x in v.iter() {
            let b = ((x >> shift) & 0xFF) as usize;
            buf[count[b]] = x;
            count[b] += 1;
        }
        std::mem::swap(v, buf);
    }
}

pub fn radix11_sort_u64_with(v: &mut Vec<u64>, buf: &mut Vec<u64>) {
    let n = v.len();
    let mut counts = vec![[0usize; 2048]; 6];
    for &x in v.iter() {
        for p in 0..6 {
            counts[p][((x >> (p * 11)) & 0x7FF) as usize] += 1;
        }
    }
    for p in 0..6 {
        if counts[p].iter().any(|&c| c == n) {
            continue;
        }
        let mut sum = 0usize;
        for c in counts[p].iter_mut() {
            let t = *c;
            *c = sum;
            sum += t;
        }
        let shift = p * 11;
        for &x in v.iter() {
            let b = ((x >> shift) & 0x7FF) as usize;
            buf[counts[p][b]] = x;
            counts[p][b] += 1;
        }
        std::mem::swap(v, buf);
    }
}

pub fn radix_bits_sort_u64(v: &mut Vec<u64>, buf: &mut Vec<u64>, bits: usize) {
    let n = v.len();
    let passes = 64usize.div_ceil(bits);
    let size = 1usize << bits;
    let mask = (size - 1) as u64;
    let mut counts = vec![vec![0usize; size]; passes];
    for &x in v.iter() {
        for (p, c) in counts.iter_mut().enumerate() {
            c[((x >> (p * bits)) & mask) as usize] += 1;
        }
    }
    for (p, c) in counts.iter_mut().enumerate() {
        if c.contains(&n) {
            continue;
        }
        let mut sum = 0usize;
        for x in c.iter_mut() {
            let t = *x;
            *x = sum;
            sum += t;
        }
        let shift = p * bits;
        for &x in v.iter() {
            let b = ((x >> shift) & mask) as usize;
            buf[c[b]] = x;
            c[b] += 1;
        }
        std::mem::swap(v, buf);
    }
}

pub struct GroupTable {
    keys: Vec<u32>,
    sums: Vec<f64>,
    cnts: Vec<u64>,
    mask: usize,
    bits: u32,
}

const EMPTY: u32 = u32::MAX;

impl GroupTable {
    pub fn new(groups: usize) -> Self {
        let cap = (groups * 2).next_power_of_two().max(16);
        GroupTable { keys: vec![EMPTY; cap], sums: vec![0.0; cap], cnts: vec![0; cap], mask: cap - 1, bits: cap.trailing_zeros() }
    }
    #[inline(always)]
    pub fn add(&mut self, k: u32, v: f64) {
        let mut i = ((k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - self.bits)) as usize;
        loop {
            let slot = self.keys[i];
            if slot == k {
                break;
            }
            if slot == EMPTY {
                self.keys[i] = k;
                break;
            }
            i = (i + 1) & self.mask;
        }
        self.sums[i] += v;
        self.cnts[i] += 1;
    }
    pub fn clear(&mut self) {
        self.keys.fill(EMPTY);
        self.sums.fill(0.0);
        self.cnts.fill(0);
    }
    pub fn groups(&self) -> usize {
        self.keys.iter().filter(|&&k| k != EMPTY).count()
    }
    pub fn total(&self) -> (f64, u64) {
        (self.sums.iter().sum(), self.cnts.iter().sum())
    }
}

pub fn group_sum(keys: &[u32], vals: &[f64], groups: usize) -> GroupTable {
    let mut t = GroupTable::new(groups);
    for i in 0..keys.len() {
        t.add(keys[i], vals[i]);
    }
    t
}

#[derive(Debug, Clone, Copy)]
pub struct CoMoment {
    pub n: f64,
    pub mx: f64,
    pub my: f64,
    pub m2x: f64,
    pub m2y: f64,
    pub cxy: f64,
}

pub fn co_moment(x: &[f64], y: &[f64]) -> CoMoment {
    let (mut n, mut mx, mut my, mut m2x, mut m2y, mut cxy) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..x.len() {
        n += 1.0;
        let dx = x[i] - mx;
        let dy = y[i] - my;
        mx += dx / n;
        my += dy / n;
        m2x += dx * (x[i] - mx);
        m2y += dy * (y[i] - my);
        cxy += dx * (y[i] - my);
    }
    CoMoment { n, mx, my, m2x, m2y, cxy }
}

impl CoMoment {
    pub fn var_x(&self) -> f64 {
        self.m2x / (self.n - 1.0)
    }
    pub fn corr(&self) -> f64 {
        self.cxy / (self.m2x * self.m2y).sqrt()
    }
}

fn merge(a: CoMoment, b: CoMoment) -> CoMoment {
    if a.n == 0.0 {
        return b;
    }
    let n = a.n + b.n;
    let (dx, dy) = (b.mx - a.mx, b.my - a.my);
    let w = a.n * b.n / n;
    CoMoment {
        n,
        mx: a.mx + dx * b.n / n,
        my: a.my + dy * b.n / n,
        m2x: a.m2x + b.m2x + dx * dx * w,
        m2y: a.m2y + b.m2y + dy * dy * w,
        cxy: a.cxy + b.cxy + dx * dy * w,
    }
}

pub fn co_moment_chunked(x: &[f64], y: &[f64]) -> CoMoment {
    let mut acc = CoMoment { n: 0.0, mx: 0.0, my: 0.0, m2x: 0.0, m2y: 0.0, cxy: 0.0 };
    // means are stored as offsets from the first element so the merge differences stay exact at large magnitudes
    let (bx, by) = (x.first().copied().unwrap_or(0.0), y.first().copied().unwrap_or(0.0));
    for (cx, cy) in x.chunks(4096).zip(y.chunks(4096)) {
        let (x0, y0, m) = (cx[0], cy[0], cx.len() as f64);
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for i in 0..cx.len() {
            sx += cx[i] - x0;
            sy += cy[i] - y0;
        }
        let (ax, ay) = (sx / m, sy / m);
        let (mut m2x, mut m2y, mut cxy) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..cx.len() {
            let (dx, dy) = (cx[i] - x0 - ax, cy[i] - y0 - ay);
            m2x += dx * dx;
            m2y += dy * dy;
            cxy += dx * dy;
        }
        acc = merge(acc, CoMoment { n: m, mx: (x0 - bx) + ax, my: (y0 - by) + ay, m2x, m2y, cxy });
    }
    acc
}

pub fn two_pass(x: &[f64], y: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let (x0, y0) = (x[0], y[0]);
    let mx = x0 + x.iter().map(|v| v - x0).sum::<f64>() / n;
    let my = y0 + y.iter().map(|v| v - y0).sum::<f64>() / n;
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for i in 0..x.len() {
        let (a, b) = (x[i] - mx, y[i] - my);
        sxx += a * a;
        syy += b * b;
        sxy += a * b;
    }
    (sxx / (n - 1.0), sxy / (sxx * syy).sqrt())
}

fn run3<F: FnMut() -> (f64, f64)>(mut f: F) -> (f64, f64) {
    let (mut best, mut ck) = (f64::MAX, 0.0);
    for _ in 0..5 {
        let (ms, c) = f();
        if ms < best {
            best = ms;
        }
        ck = c;
    }
    (best, ck)
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10_000_000);
    if std::env::args().nth(2).as_deref() == Some("dump") {
        let dir = std::env::args().nth(3).expect("dump dir");
        let w64 = |name: &str, v: &[u64]| std::fs::write(format!("{dir}/{name}.bin"), v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        let wf = |name: &str, v: &[f64]| std::fs::write(format!("{dir}/{name}.bin"), v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        let data = gen_u64(n);
        w64("a", &data);
        let keys = gen_keys(n, 1_000_000u32.min(n as u32));
        std::fs::write(format!("{dir}/k.bin"), keys.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        let vals = gen_f64(n, 0xABCDEF12345, 0.0);
        wf("v", &vals);
        let x = gen_f64(n, 0x1234_5678_9ABC, 1e9);
        let y: Vec<f64> = gen_f64(n, 0x0FED_CBA9_8765, 1e9).iter().zip(&x).map(|(b, a)| 0.5 * a + 0.5 * b).collect();
        wf("x", &x);
        wf("y", &y);
        let mut s = data.clone();
        radix_sort_u64(&mut s);
        let tab = group_sum(&keys, &vals, 1_000_000u32.min(n as u32) as usize);
        let c = co_moment(&x, &y);
        println!("sort_first={} sort_mid={} sort_last={}", s[0], s[n / 2], s[n - 1]);
        println!("groups={} group_total={:.9} group_count={}", tab.groups(), tab.total().0, tab.total().1);
        println!("corr={:.15} var_x={:.15e}", c.corr(), c.var_x());
        let cc = co_moment_chunked(&x, &y);
        println!("corr_chunked={:.15} var_chunked={:.15e}", cc.corr(), cc.var_x());
        return;
    }
    let target = if cfg!(target_arch = "wasm32") { "wasm32" } else { "native" };
    println!("impl,kernel,n,param,best_ms,checksum");

    let data = gen_u64(n);
    let (ms, ck) = run3(|| {
        let mut v = data.clone();
        let t = Instant::now();
        v.sort_unstable();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let v = black_box(v);
        (ms, (v[0] ^ v[n / 2] ^ v[n - 1]) as f64)
    });
    println!("{target}-std-sort_unstable,sort_random_u64,{n},-,{ms:.2},{ck}");
    let (ms, ck) = run3(|| {
        let mut v = data.clone();
        let t = Instant::now();
        radix_sort_u64(&mut v);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let v = black_box(v);
        (ms, (v[0] ^ v[n / 2] ^ v[n - 1]) as f64)
    });
    println!("{target}-voo-radix,sort_random_u64,{n},-,{ms:.2},{ck}");
    let mut scratch = vec![1u64; n];
    let (ms, ck) = run3(|| {
        let mut v = data.clone();
        let t = Instant::now();
        radix_sort_u64_with(&mut v, &mut scratch);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let v = black_box(v);
        (ms, (v[0] ^ v[n / 2] ^ v[n - 1]) as f64)
    });
    println!("{target}-voo-radix-prealloc,sort_random_u64,{n},-,{ms:.2},{ck}");
    let (ms, ck) = run3(|| {
        let mut v = data.clone();
        let t = Instant::now();
        radix11_sort_u64_with(&mut v, &mut scratch);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let v = black_box(v);
        (ms, (v[0] ^ v[n / 2] ^ v[n - 1]) as f64)
    });
    println!("{target}-voo-radix11-prealloc,sort_random_u64,{n},-,{ms:.2},{ck}");
    for bits in [10usize, 12, 13, 16] {
        let (ms, ck) = run3(|| {
            let mut v = data.clone();
            let t = Instant::now();
            radix_bits_sort_u64(&mut v, &mut scratch, bits);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let v = black_box(v);
            (ms, (v[0] ^ v[n / 2] ^ v[n - 1]) as f64)
        });
        println!("{target}-voo-radix{bits}g-prealloc,sort_random_u64,{n},-,{ms:.2},{ck}");
    }

    let vals = gen_f64(n, 0xABCDEF12345, 0.0);
    for groups in [100u32, 1_000_000] {
        let g = groups.min(n as u32);
        let keys = gen_keys(n, g);
        let (ms, ck) = run3(|| {
            let t = Instant::now();
            let tab = group_sum(&keys, &vals, g as usize);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let tab = black_box(tab);
            (ms, tab.groups() as f64 + tab.total().0)
        });
        println!("{target}-voo-hashagg,groupby_sum,{n},{g},{ms:.2},{ck:.4}");
        let mut tab = GroupTable::new(g as usize);
        let (ms, ck) = run3(|| {
            tab.clear();
            let t = Instant::now();
            for i in 0..keys.len() {
                tab.add(keys[i], vals[i]);
            }
            let ms = t.elapsed().as_secs_f64() * 1e3;
            black_box(&tab);
            (ms, tab.groups() as f64 + tab.total().0)
        });
        println!("{target}-voo-hashagg-prealloc,groupby_sum,{n},{g},{ms:.2},{ck:.4}");
    }

    for shift in [0.0f64, 1e9] {
        let x = gen_f64(n, 0x1234_5678_9ABC, shift);
        let y: Vec<f64> = gen_f64(n, 0x0FED_CBA9_8765, shift).iter().zip(&x).map(|(b, a)| 0.5 * a + 0.5 * b).collect();
        let (ms, ck) = run3(|| {
            let t = Instant::now();
            let c = co_moment(&x, &y);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let c = black_box(c);
            (ms, c.corr())
        });
        let c = co_moment(&x, &y);
        let (rv, rc) = two_pass(&x, &y);
        println!("{target}-voo-welford,corr_f64,{n},shift={shift:e},{ms:.2},{ck:.12}");
        println!("#check shift={shift:e} var={:.6e} ref_var={:.6e} corr={:.12} ref_corr={:.12}", c.var_x(), rv, c.corr(), rc);
        let (ms, ck) = run3(|| {
            let t = Instant::now();
            let c = co_moment_chunked(&x, &y);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let c = black_box(c);
            (ms, c.corr())
        });
        println!("{target}-voo-comoment-chunked,corr_f64,{n},shift={shift:e},{ms:.2},{ck:.12}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn radix_matches_std() {
        for n in [0usize, 1, 2, 1000, 100_003] {
            let mut a = gen_u64(n);
            let mut b = a.clone();
            radix_sort_u64(&mut a);
            b.sort_unstable();
            assert_eq!(a, b, "n={n}");
        }
        let mut a = vec![5u64; 1000];
        radix_sort_u64(&mut a);
        assert!(a.iter().all(|&x| x == 5));
        let mut a: Vec<u64> = (0..5000).map(|i| (i % 7) as u64).collect();
        let mut b = a.clone();
        radix_sort_u64(&mut a);
        b.sort_unstable();
        assert_eq!(a, b);
    }

    #[test]
    fn radix11_matches_std() {
        for n in [0usize, 1, 2, 1000, 100_003] {
            let mut a = gen_u64(n);
            let mut b = a.clone();
            let mut buf = vec![0u64; n];
            radix11_sort_u64_with(&mut a, &mut buf);
            b.sort_unstable();
            assert_eq!(a, b, "n={n}");
        }
        let mut a: Vec<u64> = (0..5000).map(|i| (i % 7) as u64).collect();
        let mut b = a.clone();
        let mut buf = vec![0u64; 5000];
        radix11_sort_u64_with(&mut a, &mut buf);
        b.sort_unstable();
        assert_eq!(a, b);
    }

    #[test]
    fn radix_bits_matches_std_for_all_widths() {
        for bits in [8usize, 10, 11, 12, 13, 16] {
            for n in [0usize, 1, 2, 1000, 100_003] {
                let mut a = gen_u64(n);
                let mut b = a.clone();
                let mut buf = vec![0u64; n];
                radix_bits_sort_u64(&mut a, &mut buf, bits);
                b.sort_unstable();
                assert_eq!(a, b, "bits={bits} n={n}");
            }
            let mut a: Vec<u64> = (0..5000).map(|i| (i % 7) as u64 | if i % 5 == 0 { 1 << 63 } else { 0 }).collect();
            let mut b = a.clone();
            let mut buf = vec![0u64; 5000];
            radix_bits_sort_u64(&mut a, &mut buf, bits);
            b.sort_unstable();
            assert_eq!(a, b, "bits={bits} with high bit");
        }
    }

    #[test]
    fn groupby_matches_hashmap() {
        for groups in [1u32, 100, 5000] {
            let n = 200_000;
            let keys = gen_keys(n, groups);
            let vals = gen_f64(n, 77, 0.0);
            let t = group_sum(&keys, &vals, groups as usize);
            let mut m: HashMap<u32, (f64, u64)> = HashMap::new();
            for i in 0..n {
                let e = m.entry(keys[i]).or_insert((0.0, 0));
                e.0 += vals[i];
                e.1 += 1;
            }
            assert_eq!(t.groups(), m.len());
            let (s, c) = t.total();
            assert_eq!(c, n as u64);
            let ref_s: f64 = m.values().map(|e| e.0).sum();
            assert!((s - ref_s).abs() / ref_s.abs() < 1e-9);
        }
    }

    #[test]
    fn chunked_matches_two_pass() {
        for shift in [0.0, 1e9] {
            let n = 200_003;
            let x = gen_f64(n, 11, shift);
            let y: Vec<f64> = gen_f64(n, 22, shift).iter().zip(&x).map(|(b, a)| 0.5 * a + 0.5 * b).collect();
            let c = co_moment_chunked(&x, &y);
            let (rv, rc) = two_pass(&x, &y);
            let rel = (c.var_x() - rv).abs() / rv;
            let cerr = (c.corr() - rc).abs();
            eprintln!("chunked shift={shift:e} rel_var_err={rel:e} corr_err={cerr:e}");
            assert!(rel < 1e-9, "var shift={shift} rel={rel:e}");
            assert!(cerr < 1e-9, "corr shift={shift} err={cerr:e}");
        }
    }

    #[test]
    fn shifted_variance_matches_unshifted() {
        let n = 200_000;
        let v0 = co_moment(&gen_f64(n, 11, 0.0), &gen_f64(n, 22, 0.0)).var_x();
        let v1 = co_moment(&gen_f64(n, 11, 1e9), &gen_f64(n, 22, 1e9)).var_x();
        assert!((v0 - v1).abs() / v0 < 1e-4, "v0={v0} v1={v1}");
    }

    #[test]
    fn comoment_matches_two_pass_and_shifted_variance_nonnegative() {
        for shift in [0.0, 1e9] {
            let n = 200_000;
            let x = gen_f64(n, 11, shift);
            let y: Vec<f64> = gen_f64(n, 22, shift).iter().zip(&x).map(|(b, a)| 0.5 * a + 0.5 * b).collect();
            let c = co_moment(&x, &y);
            let (rv, rc) = two_pass(&x, &y);
            assert!(c.var_x() > 0.0);
            // f64 spacing at 1e9 is ~1.2e-7 (~4e-7 of the 0.29 std dev), so shifted inputs cannot agree tighter than ~1e-6.
            let tol = if shift == 0.0 { 1e-9 } else { 1e-6 };
            let rel = (c.var_x() - rv).abs() / rv;
            let cerr = (c.corr() - rc).abs();
            eprintln!("shift={shift:e} rel_var_err={rel:e} corr_err={cerr:e}");
            assert!(rel < tol, "var shift={shift} rel={rel:e}");
            assert!(cerr < tol, "corr shift={shift} err={cerr:e}");
        }
    }
}
