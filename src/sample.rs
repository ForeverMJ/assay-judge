//! `random.Random(seed).sample(range(n), k)` exactly as CPython draws it, so a seeded audit picks
//! the same mutants as the Python releases did.
use std::collections::HashSet;

struct Mt {
    state: [u32; 624],
    index: usize,
}

impl Mt {
    fn new(seed: u64) -> Mt {
        // CPython seeds an int through init_by_array with its 32-bit words, low word first.
        let key: Vec<u32> = if seed >> 32 == 0 { vec![seed as u32] } else { vec![seed as u32, (seed >> 32) as u32] };
        let mut mt = Mt { state: [0; 624], index: 624 };
        mt.state[0] = 19650218;
        for i in 1..624 {
            let prev = mt.state[i - 1];
            mt.state[i] = 1812433253u32.wrapping_mul(prev ^ (prev >> 30)).wrapping_add(i as u32);
        }
        let (mut i, mut j) = (1usize, 0usize);
        for _ in 0..624.max(key.len()) {
            let prev = mt.state[i - 1];
            mt.state[i] = (mt.state[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1664525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= 624 {
                mt.state[0] = mt.state[623];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
        }
        for _ in 0..623 {
            let prev = mt.state[i - 1];
            mt.state[i] = (mt.state[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1566083941)).wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                mt.state[0] = mt.state[623];
                i = 1;
            }
        }
        mt.state[0] = 0x8000_0000;
        mt
    }

    fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            for k in 0..624 {
                let y = (self.state[k] & 0x8000_0000) | (self.state[(k + 1) % 624] & 0x7fff_ffff);
                let mut v = self.state[(k + 397) % 624] ^ (y >> 1);
                if y & 1 != 0 {
                    v ^= 0x9908_b0df;
                }
                self.state[k] = v;
            }
            self.index = 0;
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    fn below(&mut self, n: usize) -> usize {
        let bits = usize::BITS - n.leading_zeros();
        assert!((1..=32).contains(&bits));
        loop {
            let r = (self.next_u32() >> (32 - bits)) as usize;
            if r < n {
                return r;
            }
        }
    }
}

/// Indices of `k` of `n` items, in the order CPython's `sample` returns them.
pub fn sample(n: usize, k: usize, seed: u64) -> Vec<usize> {
    assert!(k <= n);
    let mut rng = Mt::new(seed);
    let mut setsize = 21usize;
    if k > 5 {
        setsize += 4usize.pow((((k * 3) as f64).ln() / 4f64.ln()).ceil() as u32); // math.log(k * 3, 4)
    }
    let mut result = Vec::with_capacity(k);
    if n <= setsize {
        let mut pool: Vec<usize> = (0..n).collect();
        for i in 0..k {
            let j = rng.below(n - i);
            result.push(pool[j]);
            pool[j] = pool[n - i - 1];
        }
    } else {
        let mut selected = HashSet::new();
        for _ in 0..k {
            let mut j = rng.below(n);
            while selected.contains(&j) {
                j = rng.below(n);
            }
            selected.insert(j);
            result.push(j);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::sample;

    #[test]
    fn matches_cpython() {
        let cases: [(usize, usize, u64, &[usize]); 5] = [
            (3371, 600, 0, &[1577, 3104, 1722, 165, 1060, 2094, 1990, 1658]),
            (100, 10, 3, &[30, 75, 69, 16, 47, 77, 60, 80]),
            (50000, 700, 0, &[25247, 49673, 27562, 2653, 16968, 33506, 31845, 26537]),
            (30, 30, 1, &[4, 18, 27, 25, 24, 2, 8, 3]),
            (10, 3, 1 << 40, &[1, 5, 9]),
        ];
        for (n, k, seed, want) in cases {
            assert_eq!(&sample(n, k, seed)[..want.len()], want, "n={n} k={k} seed={seed}");
        }
    }
}
