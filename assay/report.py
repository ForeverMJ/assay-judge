"""Turn an audit into something a reader can question."""
from collections import Counter, defaultdict
from math import sqrt


def wilson(k, n, z=1.96):
    if not n:
        return 0.0, 1.0
    p, d = k / n, 1 + z * z / n
    mid, half = (p + z * z / (2 * n)) / d, z * sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return max(0.0, mid - half), min(1.0, mid + half)


def distinct(records):
    """One record per distinct binary: two edits that compile to the same code are one mutant."""
    seen, out = set(), []
    for r in records:
        if r["status"] in ("invalid", "unchanged", "unstable") or r["digest"] in seen:
            continue
        seen.add(r["digest"])
        out.append(r)
    return out


def summarize(audit):
    live = distinct(audit["records"])
    caught = [r for r in live if r["status"] in ("killed", "timeout")]
    by = defaultdict(lambda: [0, 0])
    for r in live:
        by[r["function"]][0] += r["status"] != "survived"
        by[r["function"]][1] += 1
    return dict(statuses=dict(Counter(r["status"] for r in audit["records"])), distinct=len(live),
                caught=len(caught), survived=[r for r in live if r["status"] == "survived"],
                stages=dict(Counter(r["judge"] for r in caught)),
                functions={k: tuple(v) for k, v in by.items()})


def markdown(audit):
    s = summarize(audit)
    n, k = s["distinct"], s["caught"]
    sampled = audit["selected"] < audit["generated"]
    rate = f"{k}/{n} ({k / n:.1%})" if n else "0/0"
    if sampled and n:
        lo, hi = wilson(k, n)
        rate += f", 95% interval {lo:.1%} to {hi:.1%} over all generated mutants"
    blind = sorted(((f, t) for f, (c, t) in s["functions"].items() if c == 0), key=lambda x: -x[1])
    partial = sorted(((f, c, t) for f, (c, t) in s["functions"].items() if 0 < c < t), key=lambda x: x[1] - x[2])
    L = [f"# Judge audit: {audit['name']}", "",
         f"**Detection rate: {rate}.** The judges accepted {n - k} distinct changed binaries.", "",
         "A survivor is a changed binary the judges accepted. Some survivors behave the same as the "
         "original for every valid input, so the rate is a lower bound until each one is triaged.", "",
         "| Outcome | Mutants |", "|---|---:|"]
    names = dict(killed="Rejected by a judge", timeout="Timed out, counted as rejected", survived="Accepted",
                 unchanged="Compiled to the original binary, excluded",
                 unstable="Built differently the second time, excluded", invalid="Did not compile, excluded")
    L += [f"| {names[x]} | {s['statuses'].get(x, 0)} |" for x in names]
    L += ["", f"Source SHA-256 `{audit['sourceSha256']}`. {audit['generated']} mutants generated, "
          f"{audit['selected']} tested, seed {audit['seed']}.", "", "## Judges", ""]
    L += [f"- **{j['name']}** rejected {s['stages'].get(j['name'], 0)} distinct mutants" for j in audit["judges"]]
    L += ["", "## Functions where no change was noticed", ""]
    L += ["| Function | Distinct mutants accepted |", "|---|---:|"] + [f"| `{f}` | {t} |" for f, t in blind] if blind else ["None."]
    L += ["", "## Functions with some survivors", ""]
    L += ["| Function | Rejected | Tested |", "|---|---:|---:|"] + [f"| `{f}` | {c} | {t} |" for f, c, t in partial] if partial else ["None."]
    L += ["", "## Survivors", "", "| Line | Function | Change |", "|---:|---|---|"]
    esc = lambda t: " ".join(t.split()).replace("|", "\\|")[:70]
    L += [f"| {r['line']} | `{r['function']}` | `{esc(r['original'])}` → `{esc(r['replacement']) or '(deleted)'}` |"
          for r in sorted(s["survived"], key=lambda r: r["line"])]
    return "\n".join(L) + "\n"
