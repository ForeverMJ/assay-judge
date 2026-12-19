//! Differential inflate: zlib-rs against zlib-ng (compat), same streams, same chunking and flushes.
//! Usage: assay-zdiff FIRST_SEED COUNT   prints one line per case whose transcripts differ.
use std::ffi::{c_int, CStr};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0
    }
    fn below(&mut self, n: u64) -> u64 { if n == 0 { 0 } else { let x = self.next(); x % n } }
    fn chance(&mut self, p: u64) -> bool { self.below(100) < p }
}

const FLUSHES: [c_int; 5] = [0, 2, 4, 5, 6]; // NO_FLUSH, SYNC_FLUSH, FINISH, BLOCK, TREES

fn payload(r: &mut Rng) -> Vec<u8> {
    let cap = match r.below(4) { 0 => 64, 1 => 1024, 2 => 9000, _ => 70000 };
    let n = r.below(cap) as usize;
    let kind = r.below(4);
    let mut v = Vec::with_capacity(n);
    while v.len() < n {
        match kind {
            0 => v.push(r.next() as u8),
            1 => v.extend_from_slice(b"the quick brown fox jumps over the lazy dog "),
            2 => { let b = r.next() as u8; let k = r.below(300) as usize; v.extend(std::iter::repeat(b).take(k)); }
            _ => { if r.chance(70) { let k = r.below(40) as usize; let s = v.len().saturating_sub(r.below(2000) as usize); let e = (s + k).min(v.len()); let c = v[s..e].to_vec(); v.extend(c); } v.push(b'a' + r.below(6) as u8); }
        }
    }
    v.truncate(n);
    v
}

struct Plan { data: Vec<u8>, dict: Option<Vec<u8>>, wbits: c_int }

/// Compress with zlib-ng using random parameters and random intermediate flushes.
fn compress(r: &mut Rng) -> Plan {
    use libz_sys::*;
    let input = payload(r);
    let base = 8 + r.below(8) as c_int;
    let wbits = match r.below(3) { 0 => -base, 1 => base, _ => base + 16 };
    let level = r.below(11) as c_int - 1;
    let mem = 1 + r.below(9) as c_int;
    let strategy = r.below(5) as c_int;
    let dict = if wbits > 0 && wbits < 16 && r.chance(15) { Some(payload(r)) } else { None };
    let mut out = vec![0u8; input.len() * 2 + 1024];
    unsafe {
        let mut s: z_stream = std::mem::MaybeUninit::zeroed().assume_init();
        let mut s = &mut s as *mut z_stream;
        let ok = deflateInit2_(s, level, 8, if wbits == 8 { 9 } else if wbits == -8 { -9 } else if wbits == 24 { 25 } else { wbits }, mem, strategy, zlibVersion(), std::mem::size_of::<z_stream>() as c_int);
        assert_eq!(ok, Z_OK);
        if let Some(d) = &dict { deflateSetDictionary(s, d.as_ptr(), d.len() as u32); }
        let st = &mut *s;
        st.next_out = out.as_mut_ptr(); st.avail_out = out.len() as u32;
        let mut pos = 0;
        loop {
            let take = if r.chance(30) { r.below(4000) as usize } else { input.len() - pos }.min(input.len() - pos);
            st.next_in = input.as_ptr().add(pos) as *mut u8; st.avail_in = take as u32; pos += take;
            let flush = if pos == input.len() { Z_FINISH } else { [Z_NO_FLUSH, Z_SYNC_FLUSH, Z_FULL_FLUSH, Z_PARTIAL_FLUSH, Z_BLOCK][r.below(5) as usize] };
            let ret = deflate(s, flush);
            if flush == Z_FINISH { assert_eq!(ret, Z_STREAM_END); break; }
            if r.chance(5) { deflateParams(s, r.below(10) as c_int, r.below(5) as c_int); }
        }
        out.truncate(st.total_out as usize);
        deflateEnd(s);
    }
    Plan { data: out, dict, wbits }
}

fn corrupt(r: &mut Rng, d: &mut Vec<u8>) {
    for _ in 0..1 + r.below(3) {
        if d.is_empty() { d.push(r.next() as u8); continue; }
        let i = r.below(d.len() as u64) as usize;
        match r.below(6) {
            0 => d[i] ^= 1 << r.below(8),
            1 => d[i] = r.next() as u8,
            2 => d.truncate(i),
            3 => { let k = r.below(8) as usize; for _ in 0..k { d.insert(i, r.next() as u8); } }
            4 => { let k = r.below(64) as usize; for _ in 0..k { d.push(r.next() as u8); } }
            _ => { let j = r.below(d.len() as u64) as usize; d.swap(i, j); }
        }
    }
}

/// One side's transcript; `decide` draws the same choices on both sides because it is re-seeded.
macro_rules! transcript {
    ($lib:ident, $plan:expr, $seed:expr, $iwbits:expr) => {{
        use $lib as z;
        let plan: &Plan = $plan;
        let mut r = Rng($seed);
        let mut t: Vec<String> = Vec::new();
        let mut out = vec![0u8; 0];
        unsafe {
            let mut s: z::z_stream = std::mem::MaybeUninit::zeroed().assume_init();
            let sp = &mut s as *mut z::z_stream;
            let ret = z::inflateInit2_(sp, $iwbits, z::zlibVersion(), std::mem::size_of::<z::z_stream>() as c_int);
            t.push(format!("init {ret}"));
            if ret == 0 {
                let mut pos = 0usize; let mut stalls = 0;
                for _ in 0..20000 {
                    let rest = plan.data.len() - pos;
                    let take = if r.chance(50) { (1 + r.below(64)) as usize } else if r.chance(50) { (1 + r.below(4096)) as usize } else { rest }.min(rest);
                    let room = if r.chance(50) { 1 + r.below(64) } else { 1 + r.below(70000) } as usize;
                    let mut buf = vec![0u8; room];
                    s.next_in = plan.data.as_ptr().add(pos) as *mut u8; s.avail_in = take as u32;
                    s.next_out = buf.as_mut_ptr(); s.avail_out = room as u32;
                    let flush = FLUSHES[r.below(5) as usize];
                    let before_out = s.total_out;
                    let ret = z::inflate(sp, flush);
                    let used = take - s.avail_in as usize; pos += used;
                    let made = room - s.avail_out as usize; out.extend_from_slice(&buf[..made]);
                    let msg = if s.msg.is_null() { String::new() } else { CStr::from_ptr(s.msg).to_string_lossy().into_owned() };
                    t.push(format!("inflate f{flush} in{take} room{room} -> ret {ret} used {used} made {made} tin {} tout {} adler {:x} dtype {} msg {msg:?} mark {}", s.total_in, s.total_out, s.adler, s.data_type, z::inflateMark(sp)));
                    if ret == 2 {
                        // Z_NEED_DICT: give the right dictionary, or a wrong one sometimes
                        let d = if let Some(d) = &plan.dict { if r.chance(80) { d.clone() } else { vec![7u8; 10] } } else { vec![1u8; 5] };
                        let ret = z::inflateSetDictionary(sp, d.as_ptr(), d.len() as u32);
                        t.push(format!("setdict -> {ret}"));
                        if ret != 0 { break; }
                        continue;
                    }
                    if ret == -3 {
                        if r.chance(50) { let ret = z::inflateSync(sp); t.push(format!("sync -> {ret} tin {}", s.total_in)); pos = (s.next_in as usize) - (plan.data.as_ptr() as usize); if ret != 0 { break; } continue; }
                        break;
                    }
                    if ret == 1 || ret < -3 || ret == -2 { break; }
                    if used == 0 && s.total_out == before_out { stalls += 1; if stalls > 3 && pos == plan.data.len() { break; } } else { stalls = 0; }
                    if pos == plan.data.len() && stalls > 6 { break; }
                }
                z::inflateEnd(sp);
            }
        }
        t.push(format!("output {} bytes, fnv {:x}", out.len(), out.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))));
        t
    }};
}

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (first, count) = (a[0], a[1]);
    let mut differ = 0;
    for seed in first..first + count {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        let mut plan = compress(&mut r);
        if r.chance(50) { corrupt(&mut r, &mut plan.data); }
        let iw = match r.below(6) { 0 => 0, 1 => 47, 2 => plan.wbits, 3 => plan.wbits.signum() * (8 + r.below(8) as c_int), _ => plan.wbits };
        let s2 = r.next() | 1;
        let a = transcript!(libz_sys, &plan, s2, iw);
        let b = transcript!(libz_rs_sys, &plan, s2, iw);
        if std::env::var_os("FULL").is_some() {
            println!("seed {seed} iw {iw} wbits {} dict {} len {}", plan.wbits, plan.dict.is_some(), plan.data.len());
            for (x, y) in a.iter().zip(&b) { println!("  {} ng: {x}\n    rs: {y}", if x == y { " " } else { "*" }); }
            continue;
        }
        if a != b {
            differ += 1;
            let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
            println!("seed {seed} step {i}\n  ng: {}\n  rs: {}", a.get(i).map_or("<end>", |s| s), b.get(i).map_or("<end>", |s| s));
        }
    }
    eprintln!("{count} cases, {differ} differ");
}
