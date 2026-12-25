---
name: assay-judge
description: Check whether a project's tests would also accept a broken program. Runs the tests against do-nothing stand-ins, against the real program with one output channel changed (stdout, stderr, exit status, crash, written files), and against other builds; reports vacuous tests and what each test never looks at. Use when asked how trustworthy a test suite, CI check or migration acceptance check is, or before relying on "all tests pass" for a rewrite or port of a command-line program.
argument-hint: "[path to the program or the test folder]"
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/assay" check *), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/assay" init *)
---

# Check a test suite with assay-judge

Assay runs the project's tests many times with programs that misbehave on purpose. Only run it
where the tests are safe to run (no deploys, no network side effects); prefer a container or sandbox.

## 1. Find three things

1. **The accepted program**: the built binary or script the tests exercise (build it first if needed).
2. **The test names**: a list, or a command printing one name per line.
3. **How to run one test against a given copy of the program.** Assay puts the program, under its own
   file name, in a folder and passes that folder as `{bin}`. The test must use the program from there:
   put `{bin}` first on `PATH`, or pass `{bin}/<program name>`. Exit 0 means the test passed.

| Test setup | `run` |
|---|---|
| Shell scripts taking the program folder | `sh tests/{test}.sh {bin}` |
| Scripts calling the program by name | `env PATH={bin}:/usr/bin:/bin sh tests/{test}.sh` |
| A runner given the binary path in a variable | `env MYTOOL={bin}/mytool cargo test --test cli -- --exact {test}` |
| pytest calling the program by name | `env PATH={bin}:/usr/bin:/bin python -m pytest -q {test}` |

If the tests hard-code the program's path, ask the user before changing them; a small change that
reads the path from a variable is usually enough.

## 2. Write `checkup.toml` next to the tests

For shell, bats or pytest tests in `tests/`, `test/` or `t/`, let assay draft it first:
`"${CLAUDE_PLUGIN_ROOT}/scripts/assay" init <project folder>` (add `--program <path>` if it asks). It writes
a commented `checkup.toml` and runs the first three tests. A test that "passes WITHOUT starting the program
from {bin}" runs some other copy: fix `run` (the lines it lists that set `PATH` are the usual cause) and
run init again with `--force`, or edit the file. Otherwise write it yourself:

```toml
program = "target/debug/mytool"          # paths and commands are relative to this file
tests_command = "sh -c 'ls tests/*.sh | xargs -n1 basename | sed s/.sh$//'"
run = "sh tests/{test}.sh {bin}"
timeout = 60
[variants]                               # optional: other builds whose verdicts to compare
"release" = "target/release/mytool"
```

## 3. Run it

```sh
"${CLAUDE_PLUGIN_ROOT}/scripts/assay" check checkup.toml --out assay-checkup --jobs 4 --json
```

The first run downloads the assay binary matching this plugin from the project's GitHub releases
(checked against its SHA-256) into `~/.cache/assay-judge/`; tell the user that is what happened.
If the download fails, the command says how to install it instead.

Try one test with `--repeat 1` first. If no test passes on the accepted program, Assay stops and shows
the output of one run; fix the `run` command and try again. Runs on Linux and macOS.

## 4. Report

stdout is a JSON summary (`--json` keeps it JSON even when the shell gives the command a terminal);
`assay-checkup/checkup.md` has the per-test table.

| Key | Meaning |
|---|---|
| `vacuous` | Tests that pass with every stand-in: they cannot reject anything. Report first. |
| `standins_the_suite_accepts` | Stand-ins the whole suite accepts, e.g. `echo stdin` means it cannot tell the program from `cat`. |
| `matched_by_a_standin` | Tests whose expected result is also what a trivial program does. Not wrong alone. |
| `ignored.<probe>` | Tests that still pass when the program loses stdout, loses stderr, flips its status, changes its failure code, crashes instead of failing, or writes a corrupted file. |
| `exercised.<probe>` | In how many tests that change was actually made; read `ignored` against it. |
| `verdict_changes` | Tests whose verdict differs on another build. |
| `failing`, `flaky` | Tests left out because they did not pass twice on the accepted program. |
| `ignored_changes.<probe>.<test>` | What a probe changed that the test ignored: which call of the program, or which file. Quote it when suggesting a fix. |
| `rejected_in_setup`, `standin_timeouts` | Stand-ins a test rejected only in the harness's setup (set `setup_failure` to detect it), or that ran out of time. Neither counts as the test noticing. |
| `known`, `known_but_clean` | The `[known]` table from the config (test → reason; `--fail-on` leaves these tests out), and the listed tests that no longer have any finding. |

Tell the user, most important first: vacuous tests, stand-ins the whole suite accepts, the
channels no test checks, verdict changes. For each, suggest the smallest test change that would
notice it, e.g. compare stderr, check the exact exit code, check a written file's content. Say that
every finding is about one test: a suite can still catch a change that one of its tests ignores.
