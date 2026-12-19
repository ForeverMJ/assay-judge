"""Compare two dr_wav providers on generated audio files: fuzz.py REFERENCE_PROBE CANDIDATE_PROBE OUT [--cases N]

Files are assembled from valid chunks first; "broken" ones then get bytes changed or cut.
An input is ignored when the reference itself crashes or reads uninitialised memory.
"""
import argparse
import json
import os
import random
import struct
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

W64 = {b"riff": "726966662E91CF11A5D628DB04C10000", b"wave": "77617665F3ACD3118CD100C04F8EDB8A",
       b"fmt ": "666D7420F3ACD3118CD100C04F8EDB8A", b"fact": "66616374F3ACD3118CD100C04F8EDB8A",
       b"data": "64617461F3ACD3118CD100C04F8EDB8A"}
INFO = [b"ISFT", b"ICOP", b"INAM", b"IART", b"ICMT", b"ICRD", b"IGNR", b"IPRD", b"ITRK", b"IARL", b"ICMS", b"IKEY", b"IMED", b"ISBJ"]


class Maker:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.e = "<"

    def p(self, fmt, *v):
        return struct.pack(self.e + fmt, *v)

    def blob(self, n):
        return self.r.randbytes(n)

    def words(self, most=40):
        r = self.r
        s = bytes(r.choice(b"abc XYZ09\xe9\x80\xff") for _ in range(r.choice([0, 1, 2, 3, 8, r.randrange(most)])))
        return s + r.choice([b"\0", b"\0", b"", b"\0\0", b"\0tail"])

    def u32(self):
        return self.r.choice([0, 1, 2, 255, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, self.r.getrandbits(32)])

    def chunk(self, name, body, pad=True):
        return name + self.p("I", len(body)) + body + (b"\0" if pad and len(body) % 2 else b"")

    def fmt_data(self):
        r = self.r
        tag = r.choice([1, 1, 1, 3, 6, 7, 2, 0x11, 0xFFFE])
        ch = r.choice([1, 1, 2, 2, 3, 6, 8])
        rate = r.choice([8000, 44100, 48000, 11025, 192000])
        sub = tag
        if tag == 0xFFFE:
            sub = r.choice([1, 3, 6, 7])
        if sub in (2, 0x11):
            ch = r.choice([1, 2])
            align = r.choice([256, 512, 1024, 36, 72, 70]) * ch
            if sub == 2:
                spb = (align - 7 * ch) * 2 // ch + 2
                extra = self.p("HH", spb, 7) + b"".join(self.p("hh", *c) for c in
                        [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)])
            else:
                spb = (align - 4 * ch) * 8 // (4 * ch) + 1
                extra = self.p("H", spb)
            blocks = []
            for _ in range(r.randrange(0, 5)):
                if sub == 2:
                    head = bytes(r.randrange(7) for _ in range(ch)) + self.blob(6 * ch)
                else:
                    head = b"".join(self.p("hBB", r.randrange(-32768, 32768), r.randrange(89), 0) for _ in range(ch))
                blocks.append(head + self.blob(align - len(head)))
            data = b"".join(blocks)
            fact = self.chunk(b"fact", self.p("I", spb * len(blocks)))
            fmt = self.p("HHIIHHH", sub, ch, rate, rate * align // max(spb, 1), align, 4, len(extra)) + extra
            return fmt, fact, data
        bits = {1: r.choice([8, 16, 24, 32, 12, 20, 64]), 3: r.choice([32, 64]), 6: 8, 7: 8}[sub]
        align = (bits + 7) // 8 * ch
        n = r.choice([0, 1, 5, 33, 700])
        data = self.blob(align * n + r.choice([0, 0, 0, 1]))
        if sub == 3 and bits == 32:
            data = b"".join(self.p("f", r.choice([0.0, -0.0, 1.0, -1.0, 1.5, -3.0, r.uniform(-1, 1), 1e-30])) for _ in range(n * ch))
        if sub == 3 and bits == 64:
            data = b"".join(self.p("d", r.choice([0.0, -0.0, 1.0, -1.0, 1.5, r.uniform(-1, 1), 1e-300])) for _ in range(n * ch))
        fmt = self.p("HHIIHH", tag, ch, rate, rate * align, align, bits)
        if tag == 0xFFFE:
            fmt += self.p("HHIH", 22, bits, r.choice([0, 3, 0x3F]), sub) + bytes.fromhex("000000001000800000AA00389B71")
        elif r.random() < .3:
            fmt += self.p("H", 0)
        return fmt, b"", data

    def extras(self):
        r, out = self.r, []
        for _ in range(r.choice([0, 1, 2, 4])):
            k = r.randrange(9)
            if k == 0:
                loops, spec = r.randrange(4), self.blob(r.choice([0, 0, 3, 8]))
                out.append(self.chunk(b"smpl", self.p("9I", *[self.u32() for _ in range(7)], loops, len(spec)) +
                                      b"".join(self.p("6I", *[self.u32() for _ in range(6)]) for _ in range(loops)) + spec))
            elif k == 1:
                out.append(self.chunk(b"inst", self.blob(7)))
            elif k == 2:
                n = r.randrange(4)
                out.append(self.chunk(b"cue ", self.p("I", n) + b"".join(
                    self.p("II4sIII", self.u32(), self.u32(), b"data", self.u32(), self.u32(), self.u32()) for _ in range(n))))
            elif k == 3:
                out.append(self.chunk(b"acid", self.p("IHHfIHHf", self.u32(), 60, 0x8000, 0.0, 8, 4, 4, 120.0)))
            elif k == 4:
                fixed = b"".join(self.words(w)[:w].ljust(w, b"\0") if r.random() < .8 else b"q" * w for w in (256, 32, 32))
                out.append(self.chunk(b"bext", fixed + b"2026-12-1608:30:00" + self.p("II", self.u32(), self.u32()) +
                                      self.p("H", r.randrange(3)) + self.blob(64) + self.p("5H", *[r.getrandbits(16) for _ in range(5)]) +
                                      bytes(180) + r.choice([b"", self.words(60)])))
            elif k in (5, 6):
                subs = [self.chunk(r.choice(INFO + [b"IXXX"]), self.words()) for _ in range(r.randrange(4))]
                out.append(self.chunk(b"LIST", b"INFO" + b"".join(subs)))
            elif k == 7:
                subs = []
                for _ in range(r.randrange(4)):
                    n = r.choice([b"labl", b"note", b"ltxt", b"zzzz"])
                    body = self.p("I", self.u32()) + self.words()
                    if n == b"ltxt":
                        body = self.p("II4s4H", self.u32(), self.u32(), b"rgn ", 1, 2, 3, 4) + r.choice([b"", self.words()])
                    subs.append(self.chunk(n, body))
                out.append(self.chunk(b"LIST", b"adtl" + b"".join(subs)))
            else:
                out.append(self.chunk(r.choice([b"junk", b"abcd", b"PEAK", b"JUNK"]), self.blob(r.randrange(20))))
        return out

    def wave(self):
        r = self.r
        kind = r.choice(["riff", "riff", "riff", "rifx", "rf64", "w64", "aiff", "aifc"])
        self.e = ">" if kind in ("rifx", "aiff", "aifc") else "<"
        if kind in ("aiff", "aifc"):
            ch, n, bits = r.choice([1, 2, 3]), r.choice([0, 1, 40, 700]), r.choice([8, 16, 24, 32, 12])
            rate = bytes.fromhex(r.choice(["400BFA00000000000000", "400EAC44000000000000", "400EBB80000000000000", "400CAC44000000000000"]))
            codec = r.choice([b"NONE", b"sowt", b"fl32", b"fl64", b"alaw", b"ulaw"]) if kind == "aifc" else b"NONE"
            bits = {b"fl32": 32, b"fl64": 64, b"alaw": 8, b"ulaw": 8}.get(codec, bits)
            comm = self.p("HIH", ch, n, bits) + rate + (codec + b"\x03abc" if kind == "aifc" else b"")
            body = [self.chunk(b"COMM", comm)] + [self.chunk(b"NAME", self.words())] * r.randrange(2)
            ssnd = self.chunk(b"SSND", self.p("II", 0, 0) + self.blob((bits + 7) // 8 * ch * n))
            payload = (b"AIFC" if kind == "aifc" else b"AIFF") + b"".join(body + [ssnd])
            return kind, b"FORM" + self.p("I", len(payload)) + payload
        fmt, fact, data = self.fmt_data()
        if kind == "w64":
            def c(n, b):
                return bytes.fromhex(W64[n]) + struct.pack("<Q", len(b) + 24) + b + bytes(-len(b) % 8)
            rest = bytes.fromhex(W64[b"wave"]) + c(b"fmt ", fmt) + (c(b"fact", struct.pack("<Q", 0)) if fact else b"") + c(b"data", data)
            return kind, bytes.fromhex(W64[b"riff"]) + struct.pack("<Q", len(rest) + 24) + rest
        ex = self.extras()
        cut = r.randrange(len(ex) + 1)
        before, after = b"".join(ex[:cut]), b"".join(ex[cut:])
        d = self.chunk(b"data", data)
        if kind == "rf64":
            d = b"data" + struct.pack("<I", 0xFFFFFFFF) + d[8:]
            body = b"WAVE" + self.chunk(b"ds64", struct.pack("<QQQI", 0, len(data), 0, 0)) + self.chunk(b"fmt ", fmt) + fact + before + d + after
            return kind, b"RF64" + struct.pack("<I", 0xFFFFFFFF) + body
        body = b"WAVE" + self.chunk(b"fmt ", fmt) + fact + before + d + after
        return kind, (b"RIFX" if kind == "rifx" else b"RIFF") + self.p("I", len(body)) + body

    def case(self):
        kind, data = self.wave()
        if self.r.random() < .35:
            kind += "-broken"
            b = bytearray(data)
            for _ in range(self.r.choice([1, 1, 2, 5])):
                i = self.r.randrange(min(len(b), self.r.choice([64, 400, len(b)])))
                b[i] = self.r.choice([0, 1, 0x7F, 0x80, 0xFF, self.r.randrange(256)])
            if self.r.random() < .3:
                del b[self.r.randrange(len(b)):]
            data = bytes(b)
        return kind, data


def observe(probe, pack, count, perturb):
    """Split the probe's output per case; a crash ends that case and the rest resumes after it."""
    seen, first = {}, 0
    env = dict(os.environ, MALLOC_PERTURB_=str(perturb))
    while first < count:
        p = subprocess.run([probe, pack, str(first)], capture_output=True, env=env, timeout=600)
        parts = p.stdout.decode("latin1").split("case ")[1:]
        last = first
        for part in parts:
            n, _, text = part.partition("\n")
            last = int(n)
            seen[last] = text
        if p.returncode == 0:
            break
        seen[last] = seen.get(last, "") + f"CRASH {p.returncode}\n"
        first = last + 1
    return seen


def main():
    a = argparse.ArgumentParser()
    a.add_argument("reference"), a.add_argument("candidate"), a.add_argument("out", type=Path)
    a.add_argument("--cases", type=int, default=20000), a.add_argument("--seed", type=int, default=1)
    a.add_argument("--valid", action="store_true", help="only well-formed files")
    a.add_argument("--judge", action="store_true", help="exit 1 at the first batch with a difference")
    a = a.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    stats, groups, examples = Counter(), Counter(), {}
    size = 2000
    for batch in range(0, a.cases, size):
        cases = []
        for i in range(size):
            m = Maker(a.seed * 10**9 + batch + i)
            cases.append((*(m.wave() if a.valid else m.case()), m.r.getrandbits(16)))
        pack = a.out / "pack.bin"
        pack.write_bytes(b"".join(struct.pack("<II", len(d), plan) + d for _, d, plan in cases))
        ref, again = observe(a.reference, pack, size, 85), observe(a.reference, pack, size, 170)
        cand = observe(a.candidate, pack, size, 85)
        for i, (kind, data, plan) in enumerate(cases):
            stats["cases"] += 1
            if "CRASH" in ref[i] or ref[i] != again[i]:
                stats["reference unstable, ignored"] += 1
                continue
            stats["accepted by reference"] += ref[i].startswith("init 1")
            if ref[i] == cand.get(i):
                stats["equal"] += 1
                continue
            stats["different"] += 1
            r, c = ref[i].splitlines(), (cand.get(i) or "").splitlines()
            k = next((k for k, (x, y) in enumerate(zip(r, c)) if x != y), min(len(r), len(c)))
            x, y = (r[k] if k < len(r) else "<end>"), (c[k] if k < len(c) else "<end>")
            xs, ys = x.split(), y.split()
            field = next((p.split("=")[0] for p, q in zip(xs, ys) if p != q), "shape")
            tag = r[1].split("tag=")[1].split()[0] if len(r) > 1 and "tag=" in r[1] else "-"
            key = f"{'broken' if 'broken' in kind else 'valid'} | {kind.split('-')[0]} | {xs[0] if xs else ''} {field} | tag {tag}" + (" | CRASH" if "CRASH" in y else "")
            groups[key] += 1
            if key not in examples or len(data) < examples[key]["bytes"]:
                examples[key] = dict(bytes=len(data), plan=plan, reference=x, candidate=y, hex=data.hex())
        if a.judge and stats["different"]:
            break
    report = dict(seed=a.seed, stats=stats, groups=dict(groups.most_common()), examples=examples)
    (a.out / "differences.json").write_text(json.dumps(report, indent=1))
    print(json.dumps(stats))
    for k, n in groups.most_common(40):
        print(f"{n:6} {k}\n         C    {examples[k]['reference'][:210]}\n         Rust {examples[k]['candidate'][:210]}")
    return 1 if a.judge and stats["different"] else 0


if __name__ == "__main__":
    sys.exit(main())
