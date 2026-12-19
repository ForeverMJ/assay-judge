"""Command line: `assay check` (no source needed) and `assay audit` (mutants of a source file)."""
import argparse
import json
import os
import shutil
import sys
import tomllib
from pathlib import Path

from . import __version__

USAGE = """usage: assay check  [CONFIG] --out DIR [options]   find tests that would accept a broken program
       assay audit  CONFIG --out DIR [options]     measure how many single-point changes the judge misses
       assay --version

Run `assay check -h` or `assay audit -h` for the options."""


def progress(message):
    print(message, file=sys.stderr, flush=True)


def checkup(argv):
    from .check import CheckError, check, markdown, summary
    p = argparse.ArgumentParser(prog="assay check",
                                description="Find the tests that would also accept a broken program. "
                                            "Give a TOML config, or the options below, or both (options win).")
    p.add_argument("config", type=Path, nargs="?", help="TOML file naming the program, the tests and how to run one")
    p.add_argument("--out", type=Path, required=True, help="folder for checkup.md and check.json")
    p.add_argument("--program", help="the accepted program")
    p.add_argument("--run", help="command running one test; exit 0 = pass; {test} is the test, "
                                 "{bin} a folder holding the program under its own name")
    p.add_argument("--test", action="append", dest="tests", metavar="NAME", help="a test name; repeatable")
    p.add_argument("--tests-command", help="command printing the test names, one per line")
    p.add_argument("--variant", action="append", default=[], metavar="NAME=PATH",
                   help="another build of the program to compare; repeatable")
    p.add_argument("--timeout", type=float, help="seconds per test run (default 60)")
    p.add_argument("--repeat", type=int, help="runs on the accepted program per test (default 2)")
    p.add_argument("--jobs", type=int, default=4)
    a = p.parse_args(argv)
    config = tomllib.loads(os.path.expandvars(a.config.read_text())) if a.config else {}
    if a.config:                        # paths and commands in a config are relative to its folder
        config.setdefault("base", str(a.config.resolve().parent))
    for key in ("program", "run", "tests", "tests_command", "timeout", "repeat"):
        if getattr(a, key) is not None:
            config[key] = getattr(a, key)
    for v in a.variant:
        name, _, path = v.partition("=")
        if not path:
            p.error(f"--variant needs NAME=PATH, got {v!r}")
        config.setdefault("variants", {})[name] = path
    missing = [k for k in ("program", "run") if k not in config]
    if missing or not ("tests" in config or "tests_command" in config):
        p.error("need a program, a run command and tests (" + ", ".join(missing or ["--test or --tests-command"]) + ")")
    try:
        result = check(config, a.out, a.jobs, progress)
    except CheckError as e:
        sys.exit(f"checkup aborted: {e}")
    (a.out / "checkup.md").write_text(markdown(result))
    print(json.dumps(summary(result) | dict(report=str(a.out / "checkup.md")), ensure_ascii=False))


def mutation_audit(argv):
    from .report import markdown, summarize
    from .run import JudgeError, audit
    p = argparse.ArgumentParser(prog="assay audit", description="Measure what a judge fails to notice, "
                                "by editing the accepted source one point at a time.")
    p.add_argument("config", type=Path, help="TOML file naming the source, the build and the judges")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--limit", type=int, help="test a random sample of this many mutants")
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--function", action="append", help="only mutate this function; repeatable")
    p.add_argument("--survivors-of", type=Path, metavar="DIR", help="only retest mutants an earlier audit accepted")
    p.add_argument("--memory", default="8G", help="memory ceiling for the whole run (default 8G, 'none' to disable)")
    a = p.parse_args(argv)
    if a.memory != "none" and not os.environ.get("ASSAY_SCOPED"):
        if not shutil.which("systemd-run"):
            p.error("systemd-run is needed to enforce --memory; pass --memory none to run without a ceiling")
        os.environ["ASSAY_SCOPED"] = "1"
        os.execvp("systemd-run", ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={a.memory}",
                                  "-p", "MemorySwapMax=0", "-p", "OOMPolicy=continue", "nice", "-n", "10",
                                  sys.executable, "-m", "assay", "audit", *argv])
    config = tomllib.loads(os.path.expandvars(a.config.read_text()))
    try:
        result = audit(config, a.out, a.jobs, a.limit, a.seed, a.function, a.survivors_of, progress)
    except JudgeError as e:
        sys.exit(f"audit aborted: {e}")
    (a.out / "report.md").write_text(markdown(result))
    s = summarize(result)
    print(json.dumps(dict(distinct=s["distinct"], caught=s["caught"], accepted=len(s["survived"]),
                          statuses=s["statuses"], report=str(a.out / "report.md"))))


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if not argv or argv[0] in ("-h", "--help", "help"):
        print(USAGE)
        return
    if argv[0] == "--version":
        print(__version__)
    elif argv[0] == "check":
        checkup(argv[1:])
    elif argv[0] == "audit":
        mutation_audit(argv[1:])
    else:                                   # `assay CONFIG --out DIR` from earlier versions
        mutation_audit(argv)
