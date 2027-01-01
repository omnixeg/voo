// Global allocator for the `voo` binary on Linux (x86_64 and aarch64). Allocations of 4 MiB or more get their own 2 MiB-aligned
// anonymous mapping marked MADV_HUGEPAGE, which makes first-touch page faults far cheaper; everything else uses the system allocator.
use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU8, Ordering};

extern "C" {
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn munmap(addr: *mut u8, len: usize) -> i32;
    fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
    fn mremap(old: *mut u8, old_len: usize, new_len: usize, flags: i32, ...) -> *mut u8;
    fn open(path: *const std::ffi::c_char, flags: i32, ...) -> i32;
    fn read(fd: i32, buf: *mut std::ffi::c_void, n: usize) -> isize;
    fn close(fd: i32) -> i32;
    fn prctl(option: i32, a2: u64, a3: u64, a4: u64, a5: u64) -> i32;
}

// 0 = not probed yet, 1 = transparent huge pages usable, 2 = not usable (large allocations then use the system allocator).
// The answer is probed once, before the first large allocation, and never changes, so alloc and dealloc always agree.
static THP_MODE: AtomicU8 = AtomicU8::new(0);

fn thp_usable() -> bool {
    match THP_MODE.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let ok = probe_thp();
            THP_MODE.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
            ok
        }
    }
}

// Does not allocate. Unreadable settings count as "not usable".
fn probe_thp() -> bool {
    const PR_GET_THP_DISABLE: i32 = 42;
    unsafe {
        if prctl(PR_GET_THP_DISABLE, 0, 0, 0, 0) == 1 {
            return false;
        }
        let fd = open(c"/sys/kernel/mm/transparent_hugepage/enabled".as_ptr(), 0);
        if fd < 0 {
            return false;
        }
        let mut buf = [0u8; 128];
        let n = read(fd, buf.as_mut_ptr() as *mut std::ffi::c_void, buf.len());
        close(fd);
        n > 0 && parse_enabled(&buf[..n as usize])
    }
}

// The sysfs file looks like "always [madvise] never"; the bracketed word is the active setting.
pub fn parse_enabled(s: &[u8]) -> bool {
    !s.windows(7).any(|w| w == b"[never]")
}

const HUGE: usize = 2 << 20;
const THRESHOLD: usize = 4 << 20;
const PROT_READ_WRITE: i32 = 3;
const MAP_PRIVATE_ANONYMOUS: i32 = 0x22;
const MADV_HUGEPAGE: i32 = 14;
const MREMAP_MAYMOVE: i32 = 1;
const MAP_FAILED: usize = usize::MAX;

pub struct HugeAlloc;

fn is_large(l: &Layout) -> bool {
    l.size() >= THRESHOLD && l.align() <= HUGE && thp_usable()
}

fn span(size: usize) -> usize {
    size.next_multiple_of(HUGE)
}

// Inside a mapping of len + HUGE bytes at `raw`: (start of the 2 MiB-aligned block, bytes to unmap before it, bytes to unmap after it).
fn trim_plan(raw: usize) -> (usize, usize, usize) {
    let start = raw.next_multiple_of(HUGE);
    let head = start - raw;
    (start, head, HUGE - head)
}

// Maps span(size) zeroed bytes aligned to 2 MiB; the excess from the aligned over-allocation is unmapped again.
unsafe fn map_large(size: usize) -> *mut u8 {
    let len = span(size);
    let total = len + HUGE;
    let raw = mmap(null_mut(), total, PROT_READ_WRITE, MAP_PRIVATE_ANONYMOUS, -1, 0);
    if raw as usize == MAP_FAILED {
        return null_mut();
    }
    let (start, head, tail) = trim_plan(raw as usize);
    if head > 0 {
        munmap(raw, head);
    }
    if tail > 0 {
        munmap((start + len) as *mut u8, tail);
    }
    madvise(start as *mut u8, len, MADV_HUGEPAGE);
    start as *mut u8
}

unsafe impl GlobalAlloc for HugeAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if is_large(&layout) {
            map_large(layout.size())
        } else {
            System.alloc(layout)
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if is_large(&layout) {
            map_large(layout.size())
        } else {
            System.alloc_zeroed(layout)
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if is_large(&layout) {
            munmap(ptr, span(layout.size()));
        } else {
            System.dealloc(ptr, layout);
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_layout = Layout::from_size_align_unchecked(new_size, layout.align());
        let (old_large, new_large) = (is_large(&layout), is_large(&new_layout));
        if !old_large && !new_large {
            return System.realloc(ptr, layout, new_size);
        }
        if old_large && new_large && layout.align() <= 4096 {
            let np = mremap(ptr, span(layout.size()), span(new_size), MREMAP_MAYMOVE);
            if np as usize == MAP_FAILED {
                return null_mut();
            }
            madvise(np, span(new_size), MADV_HUGEPAGE);
            return np;
        }
        let np = self.alloc(new_layout);
        if !np.is_null() {
            std::ptr::copy_nonoverlapping(ptr, np, layout.size().min(new_size));
            self.dealloc(ptr, layout);
        }
        np
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn fill(p: *mut u8, n: usize) {
        for i in 0..n {
            *p.add(i) = (i % 251) as u8;
        }
    }
    unsafe fn check(p: *mut u8, n: usize) -> bool {
        (0..n).all(|i| *p.add(i) == (i % 251) as u8)
    }

    #[test]
    fn thp_setting_parser() {
        assert!(parse_enabled(b"always [madvise] never\n"));
        assert!(parse_enabled(b"[always] madvise never\n"));
        assert!(!parse_enabled(b"always madvise [never]\n"));
        assert!(!parse_enabled(b"always madvise [never]"));
    }

    #[test]
    fn trim_plan_aligns_and_accounts_for_every_byte() {
        let len = 4 * HUGE;
        for raw in [HUGE, HUGE + 4096, HUGE + 4096 * 511, 7 * HUGE + 4096, 3 * HUGE - 4096] {
            let (start, head, tail) = trim_plan(raw);
            assert_eq!(start % HUGE, 0, "start of {raw:#x} is 2 MiB aligned");
            assert_eq!(start, raw + head, "head reaches the aligned start");
            assert_eq!(head + len + tail, len + HUGE, "every byte is kept or trimmed");
            assert!(head < HUGE && tail <= HUGE, "at most one 2 MiB block is trimmed per side");
        }
    }

    #[test]
    fn large_allocation_is_aligned_and_zeroed() {
        unsafe {
            let l = Layout::from_size_align(8 << 20, 8).unwrap();
            let p = HugeAlloc.alloc_zeroed(l);
            assert!(!p.is_null());
            assert_eq!(p as usize % HUGE, 0, "large allocations are 2 MiB aligned");
            assert!(std::slice::from_raw_parts(p, l.size()).iter().all(|&b| b == 0));
            fill(p, l.size());
            assert!(check(p, l.size()));
            HugeAlloc.dealloc(p, l);
        }
    }

    #[test]
    fn realloc_keeps_contents_across_all_paths() {
        unsafe {
            let a = HugeAlloc;
            let mut l = Layout::from_size_align(6 << 20, 8).unwrap();
            let mut p = a.alloc_zeroed(l);
            fill(p, l.size());
            for new_size in [20 << 20, 5 << 20, 1000, 9 << 20, 100, 30 << 20] {
                let keep = l.size().min(new_size);
                p = a.realloc(p, l, new_size);
                assert!(!p.is_null());
                assert!(check(p, keep), "prefix kept when resizing {} -> {}", l.size(), new_size);
                l = Layout::from_size_align(new_size, 8).unwrap();
                fill(p, l.size());
            }
            a.dealloc(p, l);
        }
    }

    #[test]
    fn small_allocations_and_high_alignment() {
        unsafe {
            let a = HugeAlloc;
            let l = Layout::from_size_align(100, 16).unwrap();
            let p = a.alloc(l);
            fill(p, 100);
            let p = a.realloc(p, l, 5000);
            assert!(check(p, 100));
            a.dealloc(p, Layout::from_size_align(5000, 16).unwrap());
            let l = Layout::from_size_align(8 << 20, 65536).unwrap();
            let p = a.alloc_zeroed(l);
            assert_eq!(p as usize % 65536, 0);
            fill(p, l.size());
            let p = a.realloc(p, l, 12 << 20);
            assert!(check(p, 8 << 20));
            assert_eq!(p as usize % 65536, 0, "alignment kept when realloc takes the copy path");
            a.dealloc(p, Layout::from_size_align(12 << 20, 65536).unwrap());
        }
    }
}
