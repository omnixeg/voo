use std::fs::File;
use std::io::Write;
use std::time::Instant;

extern "C" {
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
}

fn hash_bytes(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in b {
        h ^= c as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^ (h >> 29)
}

struct Table<'a> {
    keys: Vec<&'a [u8]>,
    hashes: Vec<u64>,
    cnt: Vec<u64>,
    sum: Vec<i64>,
    slots: Vec<u32>,
    mask: usize,
}

impl<'a> Table<'a> {
    fn new() -> Self {
        Table { keys: vec![], hashes: vec![], cnt: vec![], sum: vec![], slots: vec![u32::MAX; 1 << 12], mask: (1 << 12) - 1 }
    }
    fn grow(&mut self) {
        let n = self.slots.len() * 2;
        let m = n - 1;
        let mut s = vec![u32::MAX; n];
        for i in 0..self.keys.len() {
            let mut p = (self.hashes[i] as usize) & m;
            while s[p] != u32::MAX {
                p = (p + 1) & m;
            }
            s[p] = i as u32;
        }
        self.slots = s;
        self.mask = m;
    }
    fn add_h(&mut self, key: &'a [u8], h: u64, c: u64, v: i64) {
        let mut p = (h as usize) & self.mask;
        loop {
            let e = self.slots[p];
            if e == u32::MAX {
                let i = self.keys.len() as u32;
                self.keys.push(key);
                self.hashes.push(h);
                self.cnt.push(c);
                self.sum.push(v);
                self.slots[p] = i;
                if self.keys.len() * 2 > self.slots.len() {
                    self.grow();
                }
                return;
            }
            let e = e as usize;
            if self.hashes[e] == h && self.keys[e] == key {
                self.cnt[e] += c;
                self.sum[e] += v;
                return;
            }
            p = (p + 1) & self.mask;
        }
    }
}

fn parse_i64(b: &[u8]) -> i64 {
    let mut v: i64 = 0;
    for &c in b {
        v = v * 10 + (c - b'0') as i64;
    }
    v
}

fn push_u64(out: &mut Vec<u8>, mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = 20;
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[i..]);
}

fn push_i64(out: &mut Vec<u8>, v: i64) {
    if v < 0 {
        out.push(b'-');
        push_u64(out, v.unsigned_abs());
    } else {
        push_u64(out, v as u64);
    }
}

fn ranges(data: &[u8], start: usize, n: usize) -> Vec<(usize, usize)> {
    let len = data.len();
    let mut cuts = vec![start];
    for i in 1..n {
        let mut p = (start + (len - start) / n * i).max(*cuts.last().unwrap());
        while p < len && data[p] != b'\n' {
            p += 1;
        }
        cuts.push((p + 1).min(len));
    }
    cuts.push(len);
    (0..n).map(|i| (cuts[i], cuts[i + 1])).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let mode = &args[2];
    let threads: usize = args[3].parse().unwrap();
    let f = File::open(path).unwrap();
    let len = f.metadata().unwrap().len() as usize;
    use std::os::unix::io::AsRawFd;
    let t0 = Instant::now();
    let data: &[u8] = unsafe {
        let p = mmap(std::ptr::null_mut(), len, 1, 2, f.as_raw_fd(), 0);
        std::slice::from_raw_parts(p, len)
    };
    let hdr_end = data.iter().position(|&c| c == b'\n').unwrap() + 1;
    let rs = ranges(data, hdr_end, threads);
    let by_int = mode == "int";
    let t1 = Instant::now();
    let tables: Vec<Table> = std::thread::scope(|sc| {
        let hs: Vec<_> = rs
            .iter()
            .map(|&(a, b)| {
                sc.spawn(move || {
                    let mut t = Table::new();
                    let mut i = a;
                    while i < b {
                        let mut e = i;
                        while e < b && data[e] != b'\n' {
                            e += 1;
                        }
                        let line = &data[i..e];
                        let c1 = line.iter().position(|&c| c == b',').unwrap();
                        let c2 = c1 + 1 + line[c1 + 1..].iter().position(|&c| c == b',').unwrap();
                        let key = if by_int { &line[c1 + 1..c2] } else { &line[..c1] };
                        t.add_h(key, hash_bytes(key), 1, parse_i64(&line[c2 + 1..]));
                        i = e + 1;
                    }
                    t
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let t_scan = t1.elapsed();
    let t2 = Instant::now();
    let parts = threads.max(1);
    let merged: Vec<Table> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..parts)
            .map(|p| {
                let tables = &tables;
                sc.spawn(move || {
                    let mut m = Table::new();
                    for t in tables {
                        for i in 0..t.keys.len() {
                            if ((t.hashes[i] >> 40) as usize) % parts == p {
                                m.add_h(t.keys[i], t.hashes[i], t.cnt[i], t.sum[i]);
                            }
                        }
                    }
                    m
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let t_merge = t2.elapsed();
    let t3 = Instant::now();
    let mut rows: Vec<(&[u8], u64, i64)> = Vec::new();
    for m in &merged {
        for i in 0..m.keys.len() {
            rows.push((m.keys[i], m.cnt[i], m.sum[i]));
        }
    }
    rows.sort_unstable_by(|a, b| a.0.cmp(b.0));
    let t_sort = t3.elapsed();
    let t4 = Instant::now();
    let mut out = Vec::with_capacity(rows.len() * 32);
    out.extend_from_slice(if by_int { b"g,c,sk\n" } else { b"s,c,sk\n" });
    for (k, c, s) in &rows {
        out.extend_from_slice(k);
        out.push(b',');
        push_u64(&mut out, *c);
        out.push(b',');
        push_i64(&mut out, *s);
        out.push(b'\n');
    }
    File::create(&args[4]).unwrap().write_all(&out).unwrap();
    let t_write = t4.elapsed();
    eprintln!(
        "threads={} scan+aggregate {:.1} | merge {:.1} | sort {:.1} | write {:.1} | total {:.1} ms | groups {}",
        threads,
        t_scan.as_secs_f64() * 1e3,
        t_merge.as_secs_f64() * 1e3,
        t_sort.as_secs_f64() * 1e3,
        t_write.as_secs_f64() * 1e3,
        t0.elapsed().as_secs_f64() * 1e3,
        rows.len()
    );
}
