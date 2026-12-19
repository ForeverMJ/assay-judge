"""Checkup: find the tests that would accept a broken program, without editing any source.

Every test that passes on the accepted program is run again with something put in the program's place:
  - stand-ins that do nothing useful (exit 0, exit 1, crash, echo stdin): a test that passes with one
    of them does not need the program at all;
  - the real program behind a wrapper that changes one observable thing (stdout, stderr, exit status,
    the exit code, a crash instead of a failure, written files): a test that still passes never looked
    at that thing;
  - other builds of the same program (another compiler, another profile, the original): a test whose
    verdict changes depends on more than the program's source.
"""
import hashlib
import json
import os
import shlex
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from .run import execute

PROBE = Path(__file__).with_name("probe.py")

STANDINS = {
    "exit 0": "exit 0",
    "exit 1": "exit 1",
    "crash": "kill -SEGV $$",
    "echo stdin": 'exec "{python}" -I -c "import sys,shutil; shutil.copyfileobj(sys.stdin.buffer, sys.stdout.buffer)"',
}
MODES = ["stdout", "stderr", "status", "exit-code", "crash", "files"]


class CheckError(RuntimeError):
    """The checkup cannot run, e.g. the program is missing or the test list cannot be read."""
    pass


def _tests(config):
    if "tests" in config:
        return list(config["tests"])
    p = subprocess.run(shlex.split(config["tests_command"]), capture_output=True, text=True,
                       timeout=config.get("timeout", 60), cwd=config.get("base"))
    if p.returncode != 0:
        raise CheckError("tests_command failed:\n" + p.stdout[-1000:] + p.stderr[-1000:])
    return p.stdout.split()


def _place(program, path):
    try:
        os.link(program, path)
    except OSError:
        shutil.copy2(program, path)


def check(config, out, jobs=4, progress=print):
    out = Path(out).resolve()             # tests run in the config's folder, so {bin} must be absolute
    out.mkdir(parents=True, exist_ok=True)
    base = Path(config.get("base", "."))
    program = (base / config["program"]).resolve()
    if not program.is_file():
        raise CheckError(f"no program at {program}")
    name = config.get("program_name", program.name)
    python = config.get("python", "/usr/bin/python3")
    timeout = config.get("timeout", 60)
    repeat = config.get("repeat", 2)
    variants = {k: (base / v).resolve() for k, v in config.get("variants", {}).items()}
    tests = _tests(config)
    work = out / "work"
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir()
    counter = iter(range(10 ** 9))

    def run(test, kind, what):
        folder = work / str(next(counter))
        bindir = folder / "bin"
        bindir.mkdir(parents=True)
        entry = bindir / name
        if kind == "real":
            _place(program if what == "accepted" else variants[what], entry)
        elif kind == "standin":
            entry.write_text("#!/bin/sh\n" + STANDINS[what].format(python=python) + "\n")
            entry.chmod(0o755)
        else:
            hidden = bindir / ".assay"
            (hidden / "real").mkdir(parents=True)
            _place(program, hidden / "real" / name)
            shutil.copy(PROBE, hidden / "probe.py")
            entry.write_text(f'#!/bin/sh\nd="${{0%/*}}"\nexec "{python}" -I "$d/.assay/probe.py" {what} "$d" "$0" "$@"\n')
            entry.chmod(0o755)
        code, log, took = execute(config["run"], timeout, cwd=base, bin=str(bindir), test=test)
        applied = set()
        if kind == "probe" and (bindir / ".assay" / "log").exists():
            applied = set((bindir / ".assay" / "log").read_text().split())
        shutil.rmtree(folder, ignore_errors=True)
        return dict(test=test, kind=kind, what=what, exit=code, seconds=round(took, 2),
                    applied=sorted(applied), log=log[-400:] if code != 0 else "")

    def batch(items):
        with ThreadPoolExecutor(jobs) as pool:
            return list(pool.map(lambda a: run(*a), items))

    first = [(t, "real", "accepted") for t in tests for _ in range(repeat)]
    first += [(t, "real", v) for t in tests for v in variants]
    records = batch(first)
    baseline = {t: [r["exit"] for r in records if r["test"] == t and r["what"] == "accepted"] for t in tests}
    passing = [t for t in tests if all(c == 0 for c in baseline[t])]
    if not passing:
        shutil.rmtree(work, ignore_errors=True)
        first = next(r for r in records if r["what"] == "accepted")
        raise CheckError(f"no test passes on the accepted program, so there is nothing to check. "
                         f"Output of `{first['test']}`:\n{first['log']}")
    progress(f"{len(passing)} of {len(tests)} tests pass on the accepted program; checking them")

    second = [(t, "standin", s) for t in passing for s in STANDINS]
    second += [(t, "probe", m) for t in passing for m in ["through", "buffered", *MODES]]
    records += batch(second)
    shutil.rmtree(work, ignore_errors=True)

    result = dict(name=config.get("name", name), program=str(program),
                  programSha256=hashlib.sha256(program.read_bytes()).hexdigest(),
                  variants={k: str(v) for k, v in variants.items()}, run=config["run"],
                  repeat=repeat, tests=tests, records=records)
    (out / "check.json").write_text(json.dumps(result, ensure_ascii=False, indent=1))
    return result


def classify(result):
    """Per test: baseline verdict, stand-ins that pass, what each probe found, variant verdicts."""
    by = {t: [r for r in result["records"] if r["test"] == t] for t in result["tests"]}
    rows = {}
    for t, rs in by.items():
        base = [r["exit"] for r in rs if r["kind"] == "real" and r["what"] == "accepted"]
        verdict = "pass" if all(c == 0 for c in base) else "fail" if all(c != 0 for c in base) else "flaky"
        row = dict(baseline=verdict, standins={}, probes={},
                   variants={r["what"]: r["exit"] == 0 for r in rs if r["kind"] == "real" and r["what"] != "accepted"})
        for r in rs:
            if r["kind"] == "standin":
                row["standins"][r["what"]] = r["exit"] == 0
        probes = {r["what"]: r for r in rs if r["kind"] == "probe"}
        if probes:
            for m in MODES:
                r = probes[m]
                if probes["buffered" if m in ("stdout", "stderr") else "through"]["exit"] != 0:
                    row["probes"][m] = "n/a"
                elif m not in r["applied"]:
                    row["probes"][m] = "not exercised"
                elif r["exit"] == 0:
                    row["probes"][m] = "ignored"
                else:
                    row["probes"][m] = "noticed"
        rows[t] = row
    return rows


def summary(result):
    """The findings as plain data, for scripts and agents."""
    rows = classify(result)
    passing = [t for t, r in rows.items() if r["baseline"] == "pass"]
    vacuous = [t for t in passing if rows[t]["standins"] and all(rows[t]["standins"].values())]
    trivial = [t for t in passing if any(rows[t]["standins"].values()) and t not in vacuous]
    accepted = [x for x in STANDINS if passing and not any(rows[t]["standins"].get(x) is False for t in passing)]
    ignored = {m: [t for t in passing if rows[t]["probes"].get(m) == "ignored"] for m in MODES}
    exercised = {m: sum(rows[t]["probes"].get(m) in ("ignored", "noticed") for t in passing) for m in MODES}
    flips = {t: [v for v, ok in r["variants"].items() if ok != (r["baseline"] == "pass")]
             for t, r in rows.items() if r["baseline"] != "flaky"}
    return dict(tests=len(rows), passing=len(passing), failing=[t for t in rows if rows[t]["baseline"] == "fail"],
                flaky=[t for t in rows if rows[t]["baseline"] == "flaky"], vacuous=vacuous,
                matched_by_a_standin=trivial, standins_the_suite_accepts=accepted,
                ignored=ignored, exercised=exercised, verdict_changes={t: v for t, v in flips.items() if v})


def _n(k, one, many):
    return f"{k} {one if k == 1 else many}"


def markdown(result):
    rows = classify(result)
    s = summary(result)
    passing = [t for t, r in rows.items() if r["baseline"] == "pass"]
    vacuous, trivial = s["vacuous"], s["matched_by_a_standin"]
    suite = {x: x not in s["standins_the_suite_accepts"] for x in STANDINS}
    blind = s["ignored"]
    seen = s["exercised"]
    L = [f"# Judge checkup: {result['name']}", "",
         f"Program `{result['program']}`, SHA-256 `{result['programSha256'][:16]}…`.", "",
         f"- **{len(passing)} of {_n(len(rows), 'test', 'tests')} pass** on the accepted program "
         f"({result['repeat']} runs each; the others are not checked further).",
         f"- **{_n(len(vacuous), 'test passes', 'tests pass')} with every stand-in**, so "
         f"{'it cannot' if len(vacuous) == 1 else 'they cannot'} reject any program "
         "(often a test that skips itself in this environment).",
         f"- {_n(len(trivial), 'more test passes', 'more tests pass')} with at least one stand-in: on their inputs "
         "the right answer is also what a trivial program does, so on their own they cannot tell the program from it.",
         "- " + ("The suite as a whole rejects every stand-in." if all(suite.values()) else
                 "**The suite as a whole accepts the stand-in" + ("s " if sum(not v for v in suite.values()) > 1 else " ")
                 + ", ".join(f"`{x}`" for x, v in suite.items() if not v) + "**."),
         "- Probes (each line counts the tests in which that change was actually made):"]
    labels = {"stdout": "lose its standard output", "stderr": "lose its error messages",
              "status": "exit with the opposite status", "exit-code": "fail with a different exit code",
              "crash": "crash instead of failing cleanly", "files": "write a corrupted file"}
    for m in MODES:
        L.append(f"  - **{len(blind[m])} of {seen[m]}** that made the program {labels[m]} did not notice.")
    flips = {t: {v: ok for v, ok in r["variants"].items() if ok != (r["baseline"] == "pass")}
             for t, r in rows.items() if r["baseline"] != "flaky"}
    flips = {t: v for t, v in flips.items() if v}
    if result["variants"]:
        L.append(f"- **{_n(len(flips), 'test changes', 'tests change')} verdict** when the program is replaced by another build.")
    L += ["", "## Tests", "",
          "Stand-ins: ✗ the test rejected it, **pass** the test accepted it. Probes: ✓ noticed, "
          "**ignored** the change was made and the test still passed, · nothing to change "
          "(e.g. the program wrote no stderr), n/a the wrapper alone broke the test.", "",
          "| Test | Baseline | " + " | ".join(STANDINS) + " | " + " | ".join(MODES) + " |",
          "|---|---|" + "---|" * (len(STANDINS) + len(MODES))]
    mark = {"noticed": "✓", "ignored": "**ignored**", "not exercised": "·", "n/a": "n/a"}
    for t, r in rows.items():
        s = [("**pass**" if r["standins"][x] else "✗") if x in r["standins"] else "" for x in STANDINS]
        p = [mark[r["probes"][m]] if m in r["probes"] else "" for m in MODES]
        L.append(f"| `{t}` | {r['baseline']} | " + " | ".join(s + p) + " |")
    if result["variants"]:
        L += ["", "## Other builds", "", "| Test | accepted | " + " | ".join(result["variants"]) + " |",
              "|---|---|" + "---|" * len(result["variants"])]
        for t, r in rows.items():
            cells = ["pass" if r["variants"][v] else "fail" for v in result["variants"]]
            cells = [f"**{c}**" if (c == "pass") != (r["baseline"] == "pass") else c for c in cells]
            L.append(f"| `{t}` | {r['baseline']} | " + " | ".join(cells) + " |")
        L += ["", "Bold: differs from the accepted program."]
    L += ["", "## Reading this", "",
          "- A test that passes with every stand-in decides nothing. One that passes with some of them is not "
          "wrong, but it adds nothing against the mistakes those stand-ins stand for.",
          "- *ignored* is per test: a suite can still be strong if other tests notice the same change.",
          "- To drop stdout or stderr the wrapper holds both outputs until the program exits; tests that "
          "depend on timing or on the order of stdout and stderr then show n/a in those two columns.",
          "- Files are watched only under the working directory (three levels) and on the command line."]
    return "\n".join(L) + "\n"
