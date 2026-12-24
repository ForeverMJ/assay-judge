# Assay (assay-judge)

Your migration passed its tests. Would those tests also have passed a broken program?

Assay checks the judge, not the code. A judge is whatever accepted the work: a test suite, a CI script, the acceptance check of a C-to-Rust translation. Assay runs it against programs that are wrong on purpose and lists every test that did not notice.

![assay check on the six-test quickstart suite: all six tests pass on the accepted program, yet large-input also passes with every wrong program, missing-file passes when the program exits 1 or crashes, and several tests ignore a lost error message, an inverted exit status or a corrupted file](docs/img/quickstart-checkup.svg)

From the report of `assay check examples/quickstart/checkup.toml --out /tmp/qs`:

```text
- 6 of 6 tests pass on the accepted program (2 runs each; the others are not checked further).
- 1 test passes with every stand-in, so it cannot reject any program: the program was never started (the test skips itself or runs something else).
  - 1 of 1 that made the program crash instead of failing cleanly did not notice.
  - 1 of 1 that made the program write a corrupted file did not notice.
- 2 tests change verdict when the program is replaced by another build.
```

On the published acceptance tests of [C2SaferRust](findings/c2saferrust.md), a checkup found that the uniq tests cannot tell uniq from `cat`. Three tests across the seven tools pass whatever program they run, and eight change verdict when the same code is built with a newer compiler.

Status: early (0.4). One static binary for Linux or macOS; nothing else is needed where the tests run.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/ForeverMJ/assay-judge/main/install.sh | sh
```

The script downloads the binary for your platform from the [latest release](https://github.com/ForeverMJ/assay-judge/releases), checks its SHA-256 and puts it in `~/.local/bin`. With a Rust toolchain you can instead run `cargo install --git https://github.com/ForeverMJ/assay-judge`.

## Try it

```sh
git clone https://github.com/ForeverMJ/assay-judge && cd assay-judge
assay check examples/quickstart/checkup.toml --out /tmp/qs
```

The example takes under a second. It is a six-test suite for a small uniq, and each test's comment says what is wrong with it. The command prints, in part:

```
1 test passes with every stand-in, so it cannot reject any program.
Never started the program (skipped itself, or ran something else):
  large-input

2 more tests pass with some stand-ins, so on their own they cannot tell the program from them:
  counts-lines  echo stdin
  missing-file  exit 1, crash

When the program ...              tests that still passed
  loses its standard output       0 of 3
  loses its error messages        1 of 1    missing-file
  exits with the opposite status  3 of 5    counts-lines, removes-duplicates, counts-repeats
```

The table with every test is in `/tmp/qs/checkup.md`.

## Check your own tests

Start with `assay init` in the project's folder:

```sh
assay init            # writes checkup.toml, then runs the first three tests on the program
```

It looks for the built program (in the folder itself, `target/debug`, `build`, `bin` and the like; when there are several, the one the tests name most) and for tests in `tests/`, `test/` or `t/`: shell scripts (leaving out helpers that other scripts source), bats files, or pytest files. The tests are pointed at the program by putting `{bin}` first on `PATH`. Every guess is a comment in the file. The trial run says, for each test, whether it passes and whether it started the program from `{bin}`; a test that passes without starting it either skips itself or calls the program by a fixed path, and then needs the change described below. Pass `--program PATH` when the guess is wrong. Suites driven by their own runner (zstd's `run.py`, git's test-lib, rsync's `runtests.py`) need a config written by hand.

You need the accepted program, the names of the tests, and a command that runs one test against a folder holding the program. That is either a file:

```toml
# checkup.toml (paths are relative to this file)
program = "target/debug/mytool"
tests = ["basic", "errors"]              # or: tests_command = "a command printing one test name per line"
run = "sh tests/{test}.sh {bin}"         # exit 0 = pass; {bin} = a folder holding the program under its own name
timeout = 60
# probes = ["status", "exit-code", "crash", "files"]   # optional: only these probes (default: all six)
# command_memory_gib = 8                 # optional: address-space ceiling per test command (default 4, or "none")
# files_ignore = ["*.log", "tmp/"]       # optional: files the files probe leaves alone (.gitignore-style patterns)
# setup_failure = "Bail out!|there is no working Git"   # optional: output that marks a failure in the harness's setup
# [known]                                 # optional: tests whose findings you looked at and keep, with the reason
# large-input = "skips itself unless the 1 GB fixture is there"

[variants]                               # optional: other builds to compare
"release" = "target/release/mytool"
```

or the same on the command line:

```sh
assay check --program target/debug/mytool --run 'sh tests/{test}.sh {bin}' \
            --test basic --test errors --variant release=target/release/mytool --out checkup
```

(`--probe NAME`, repeatable, and `--command-memory GIB|none` stand for the two optional keys.)

Your tests must find the program through `{bin}`, for example by putting it first on `PATH` or by passing it as an argument.

Each test that passes twice on the accepted program is run again:

- **with stand-ins** in place of the program: one that exits 0, one that exits 1, one that crashes, and one that copies stdin to stdout. If a test passes with every stand-in, it cannot reject anything; the report also says whether it started the program at all, which tells a test that skipped itself from one that ran the program and checked nothing. If the whole suite passes with one of them, the suite cannot tell your program from that stand-in.
- **with probes**: the real program behind a wrapper that changes one observable thing. The wrapper can drop stdout, drop stderr, flip the exit status, change the failure code, turn a failure into a crash, or corrupt the files the program wrote. A test that still passes never looked at that thing. The wrapper starts the program as it was started itself: by the name it was called by (a link such as `zstdcat` works), with the same ignored signals and signal mask. It adds about 1 ms per call.
- **with the other builds** you name, such as another compiler, a release profile or the original program. A test whose verdict changes depends on more than the program's source.

Two outcomes are neither a pass nor a rejection. A run that **times out** is reported as a timeout: a test that waits forever for a stand-in's answer has not shown it can reject one. A run whose output matches **`setup_failure`** failed in the harness's own setup, before any of the test's checks ran (git's test-lib, for one, refuses to start without a working `git init`); the report counts these apart, so a suite is not called strong because its setup breaks. When a probe's change goes unnoticed, the report says what it changed: which call of the program (its arguments) or which file.

At a terminal the command prints a short text summary; piped or redirected, or with `--json`, it prints the same findings as JSON for scripts and agents. It writes `checkup.md` and the raw runs (`check.json`) to the output folder. `--fail-on vacuous` (or `suite`) makes it exit 1 when it finds vacuous tests (or stand-ins the whole suite accepts), for any CI system. Tests listed under `[known]` with a reason are still reported, marked known, but do not fail the run; a listed test with nothing left to find is reported too, so the list does not outlive its reasons.

The stand-ins and probes are the assay binary itself, linked into `{bin}` under the program's name, so the tests' environment needs no interpreter: a static Linux build runs in any container. If the tests run in a sandbox, mount `{bin}` there writable.

## Use it in Claude Code

```text
/plugin install assay-judge --marketplace ForeverMJ/assay-judge
```

On Claude Code older than 2.1.275, run `/plugin marketplace add ForeverMJ/assay-judge`, then `/plugin install assay-judge@assay-judge`.

Then ask, for example, "check whether my tests would catch a broken build of this tool". The skill finds the program and the tests, writes `checkup.toml`, runs the checkup and explains the results. Nothing else needs installing: on first use the plugin downloads the assay release that matches its version, checks its SHA-256 and keeps it in `~/.cache/assay-judge/`. Other agents can do the same from [`docs/agents.md`](docs/agents.md), since the command line and its JSON output are the whole interface.

## Use it in GitHub Actions

```yaml
- uses: ForeverMJ/assay-judge@main
  with:
    config: tests/checkup.toml     # build the program in an earlier step
    fail-on: vacuous               # none (default), vacuous, or suite
```

The report goes to the job summary. The step's outputs are `summary` (the JSON) and `vacuous` (a count). The action downloads the release binary it is pinned to (`@v0.4.0`), or the latest one for `@main`.

## Measure a judge with mutants

`assay audit` goes further when you have the source. It edits the accepted code one point at a time and rebuilds it. Edits that compile to the original binary are dropped, and the rest go to the judge. Every changed binary the judge accepts is listed, and functions where the judge noticed no change come first.

```toml
# judge.toml
source = "src/lib.rs"
build = "rustc -O --crate-type=cdylib {source} -o {output}"

[[judge]]
name = "tests"
command = "./check.sh {output}"
timeout = 60
```

```sh
assay audit judge.toml --out audit --jobs 4 --limit 600
```

- `{source}` is the changed file and `{output}` the binary built from it. Several judges run in order, and a mutant stops at the first rejection.
- Supported sources: Rust and C; mutants are attributed to functions found by `fn` in Rust and by the shape of a C definition in `.c` and `.h` files (set `function_pattern`, a regex whose first group is the name, for anything else). Python sources are parsed by `python3` itself (set `ASSAY_PYTHON` to choose another); use `assay normalize-python {source} {output}` as their build step.
- `--limit N --seed S` tests a random sample; the same seed picks the same mutants as earlier releases, including the Python ones.
- Before reporting a survivor, Assay builds it a second time. If that build matches the original binary, it is counted as unchanged; if it differs from the first build, the survivor is excluded as unstable.
- The audit aborts if a judge rejects the unmodified code or if the build is not reproducible.
- `--survivors-of DIR` asks a new judge only about what the old ones accepted.
- Like `check`, it prints text at a terminal (the rate and the functions where no change was noticed) and JSON otherwise or with `--json`; `report.md` lists every survivor.
- On Linux the whole run is held under `--memory` (default 8G, via `systemd-run`), and each command under 4 GiB of address space (`command_memory_gib`). macOS has neither, so pass `--memory none` there; its linker also tends to give a different binary on every build, which the audit detects and refuses.

Reading the result:

- **The rate is a lower bound.** Some survivors behave like the original on every valid input.
- **A survivor is not a bug in your code.** It is a change the judge would not catch. To show a real miss, find an input where the accepted code and its reference disagree.
- **A high rate is not proof of correctness.** Single-point edits are not every mistake a person or an agent makes.

## Findings

- [C2SaferRust](findings/c2saferrust.md): checkup of the acceptance tests of an LLM C-to-Rust translator.
- [dr_wav](findings/dr_wav.md): mutation audit of an agent-translated audio decoder. A four-second differential check raised detection from 47% to 76%.
- [uutils with GNU's tests](findings/uutils-gnu-tests.md): GNU's `wc-nbsp.sh` skips its checks when wc gets NBSP wrong, which hid a uutils wc bug in single-byte locales. Reported as [uutils/coreutils#17706](https://github.com/uutils/coreutils/issues/17706).
- [zstd](findings/zstd.md): the regression test for a decoder fix passes without the fix, and a broken `--version` silently turns off checks in 12 tests. Reported as [meta/zstd#5225](https://github.com/meta/zstd/issues/5225).
- [ripgrep](findings/ripgrep.md): 58 integration tests accept a crash as the expected error. Reported as [BurntSushi/ripgrep#3675](https://github.com/BurntSushi/ripgrep/issues/3675).
- [fish](findings/fish.md): four tests pass with a fish that does nothing.
- Issues found while auditing: [zlib-rs#654](https://github.com/trifectatechfoundation/zlib-rs/issues/654), [uutils/coreutils#17644](https://github.com/uutils/coreutils/issues/17644) (fixed).

The configurations behind these are in [`subjects/`](subjects/README.md).

## Limits

- **Platform and inputs:** Linux and macOS (Linux is what the findings were made on), and command-line programs only. Library migrations need an API-level harness.
- **What the probes see:** files are watched under the test's working directory (three levels deep, at most 2,000 files not matched by `files_ignore`; the report says when there were more) and on the command line. Dropping stdout or stderr holds that output until the program exits, so tests that depend on timing show n/a in those two columns, and a program that talks to a peer over its stdout (an rsync server, for example) can hang: leave those probes out with `probes`.
- **Memory:** each test command runs under 4 GiB of address space unless `command_memory_gib` says otherwise; a suite that allocates more on purpose fails on the accepted program until you raise it.
- **Leftover processes:** after each run Assay kills the run's session and, on Linux, every process that still carries the run's mark in its environment, so a daemon a test started with its own session does not outlive it. A process that clears its environment escapes this.
- **Granularity:** every finding is about one test. A suite can still catch a change that one of its tests ignores.

## Development

```sh
cargo test
```

Releases are built by `.github/workflows/release.yml` when a `v*` tag is pushed. The plugin downloads the release named by the version in `.claude-plugin/plugin.json`, so raise that version only together with a release. Version 0.1 was written in Python; it is tagged `v0.1.0-python`.

MIT license.
