"""Build every mutant, drop the ones that change nothing, ask the judges about the rest."""
import hashlib
import json
import os
import random
import resource
import shlex
import signal
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from . import python
from .mutate import FUNCTION, generate
from .report import distinct


class JudgeError(RuntimeError):
    """The audit itself cannot be trusted, e.g. the judge rejects the unmodified code."""


COMMAND_MEMORY = 4 << 30    # address space per process, so one runaway mutant cannot end the audit


def _limit():
    resource.setrlimit(resource.RLIMIT_AS, (COMMAND_MEMORY, COMMAND_MEMORY))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def execute(command, timeout, cwd=None, **values):
    """Run a command template. Returns (exit code or None on timeout, output tail, seconds)."""
    args = [a.format(**values) for a in shlex.split(command)]
    began = time.monotonic()
    p = subprocess.Popen(args, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, start_new_session=True, preexec_fn=_limit)
    try:
        out, _ = p.communicate(timeout=timeout)
        code = p.returncode
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        out, _ = p.communicate()
        code = None
    return code, out.decode("utf-8", "replace")[-1500:], time.monotonic() - began


def audit(config, out, jobs=4, limit=None, seed=0, functions=None, survivors=None, progress=print):
    global COMMAND_MEMORY
    if "command_memory_gib" in config:        # some test suites allocate more than the default on purpose
        COMMAND_MEMORY = int(config["command_memory_gib"]) << 30
    source_path = Path(config["source"])
    source = source_path.read_text()
    judges = config["judge"]
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    if source_path.suffix == ".py":
        everything = python.generate(source)
    else:
        everything = generate(source, config.get("function_pattern", FUNCTION))
    if functions:
        everything = [m for m in everything if m.function in functions]
    if survivors:                             # ask new judges only about what earlier judges accepted
        previous = json.loads((Path(survivors) / "audit.json").read_text())
        if previous["sourceSha256"] != hashlib.sha256(source.encode()).hexdigest():
            raise JudgeError("the earlier audit covers a different source")
        keep = {r["id"] for r in distinct(previous["records"]) if r["status"] == "survived"}
        everything = [m for m in everything if m.id in keep]
    chosen = everything
    if limit and limit < len(everything):
        chosen = sorted(random.Random(seed).sample(everything, limit), key=lambda m: m.id)

    with tempfile.TemporaryDirectory(prefix="assay-") as tmp:
        tmp = Path(tmp)

        def build(text, name):
            folder = tmp / name
            folder.mkdir()
            src, binary = folder / source_path.name, folder / "artifact"
            src.write_text(text)
            code, log, _ = execute(config["build"], config.get("build_timeout", 120), source=src, output=binary)
            if code != 0 or not binary.exists():
                return src, None, log
            digest = hashlib.sha256(binary.read_bytes()).hexdigest()
            return src, digest, log

        def consult(src, binary_dir):
            seconds = 0
            for j in judges:
                code, log, took = execute(j["command"], j.get("timeout", 60), source=src,
                                          output=binary_dir / "artifact")
                seconds += took
                if code != 0:
                    return dict(status="timeout" if code is None else "killed", judge=j["name"],
                                exit=code, log=log[-600:], seconds=round(seconds, 2))
            return dict(status="survived", seconds=round(seconds, 2))

        def control(name):
            src, digest, log = build(source, name)
            if digest is None:
                raise JudgeError("the unmodified source does not build:\n" + log)
            verdict = consult(src, src.parent)
            if verdict["status"] != "survived":
                raise JudgeError(f"judge {verdict['judge']} rejects the unmodified source:\n{verdict['log']}")
            return digest

        base = control("control-before")
        if control("control-repeat") != base:
            raise JudgeError("the build is not reproducible, so unchanged binaries cannot be recognised")
        progress(f"{len(everything)} mutants generated, {len(chosen)} selected; judges accept the original")

        def attempt(m):
            src, digest, log = build(m.apply(source), f"m{m.id}")
            record = dict(id=m.id, operator=m.operator, function=m.function, line=m.line,
                          original=source[m.start:m.end], replacement=m.replacement, digest=digest)
            if digest is None:
                record |= dict(status="invalid")
            elif digest == base:
                record |= dict(status="unchanged")
            else:
                record |= consult(src, src.parent)
            for f in src.parent.iterdir():
                f.unlink()
            return record

        records = []
        with ThreadPoolExecutor(jobs) as pool, open(out / "mutants.jsonl", "w") as stream:
            for n, r in enumerate(pool.map(attempt, chosen), 1):
                records.append(r)
                stream.write(json.dumps(r, ensure_ascii=False) + "\n")
                if n % 200 == 0:
                    progress(f"{n}/{len(chosen)}")
        # A survivor is reported only if building it again gives the same binary: a stale or
        # contaminated build, or a non-reproducible one, must not count as a change nobody noticed.
        survivors = [r for r in records if r["status"] == "survived"]
        if survivors:
            progress(f"rebuilding {len(survivors)} survivors to confirm them")
            by_id = {m.id: m for m in chosen}

            def confirm(r):
                src, digest, _ = build(by_id[r["id"]].apply(source), f"c{r['id']}")
                for f in src.parent.iterdir():
                    f.unlink()
                if digest == base:
                    r |= dict(status="unchanged", rebuilt=digest)
                elif digest != r["digest"]:
                    r |= dict(status="unstable", rebuilt=digest)

            with ThreadPoolExecutor(jobs) as pool:
                list(pool.map(confirm, survivors))
            with open(out / "mutants.jsonl", "w") as stream:
                stream.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in records)
        control("control-after")

    result = dict(name=config.get("name", source_path.name), source=str(source_path),
                  sourceSha256=hashlib.sha256(source.encode()).hexdigest(), artifactSha256=base,
                  judges=[dict(name=j["name"], command=j["command"]) for j in judges],
                  generated=len(everything), selected=len(chosen), seed=seed, records=records)
    (out / "audit.json").write_text(json.dumps(result, ensure_ascii=False, indent=1))
    return result
