# Using Assay from an agent

Give this page to a coding agent that should check whether a test suite can tell a correct program
from a broken one. Assay is a command-line tool; no server or plugin is needed.

## Run it

```sh
assay check checkup.toml --out checkup --json
```

If `assay` is not installed, install it (ask the user first; it downloads a binary from GitHub releases):

```sh
curl -fsSL https://raw.githubusercontent.com/ForeverMJ/assay-judge/main/install.sh | sh   # or: cargo install --git https://github.com/ForeverMJ/assay-judge
```

## Write `checkup.toml`

Try `assay init` first (version 0.5 and later). It writes a draft config for shell, bats or pytest tests and runs the first three tests; read its output: a test that "passes WITHOUT starting the program from {bin}" means the run command or the tests need changing. Otherwise write the config yourself:

Find three things in the project:

1. **The accepted program**: the built binary or script the tests exercise.
2. **The test names**: a fixed list, or a command that prints one name per line.
3. **How to run one test against a given copy of the program.** Assay puts the program, under its own file name, in a folder and passes that folder as `{bin}`. The test must use the program from there, usually by putting `{bin}` first on `PATH` or by passing a path such as `{bin}/mytool`. Exit 0 means the test passed.

```toml
program = "target/debug/mytool"                # relative to this file
tests_command = "sh -c 'ls tests/*.sh | xargs -n1 basename | sed s/.sh$//'"
run = "sh tests/{test}.sh {bin}"
timeout = 60
[variants]                                     # optional
"release" = "target/release/mytool"
```

Common shapes for `run`:

| Test setup | `run` |
|---|---|
| Shell scripts taking the program folder | `sh tests/{test}.sh {bin}` |
| Scripts calling the program by name | `env PATH={bin}:/usr/bin:/bin sh tests/{test}.sh` |
| A test runner given the binary path | `env MYTOOL={bin}/mytool cargo test --test cli -- --exact {test}` |
| pytest calling the program by name | `env PATH={bin}:/usr/bin:/bin python -m pytest -q {test}` |

Check the config first with one test and `--repeat 1`. If no test passes on the accepted program, Assay stops and prints the output of one run, which usually shows a wrong path.

## Read the JSON on stdout

`--json` asks for JSON even if your shell tool gives commands a terminal; without it Assay prints text to a terminal and JSON to anything else.

| Key | Meaning |
|---|---|
| `vacuous` | Tests that pass with every stand-in, so they cannot reject anything. Report these first. |
| `standins_the_suite_accepts` | Stand-ins the whole suite accepts, e.g. `echo stdin`: the suite cannot tell the program from `cat`. |
| `matched_by_a_standin` | Tests whose expected result is also what a trivial program does on their inputs. Not wrong by themselves. |
| `ignored.<probe>` | Tests that still pass after that change to the program's behaviour (`stdout`, `stderr`, `status`, `exit-code`, `crash`, `files`). |
| `exercised.<probe>` | How many tests the change was actually made in; compare with `ignored`. |
| `verdict_changes` | Tests whose verdict differs on another build. |
| `failing`, `flaky` | Tests left out because they did not pass twice on the accepted program. |
| `ignored_changes.<probe>.<test>` | What a probe changed that the test ignored: which call of the program, or which file. Quote it when suggesting a fix. |
| `rejected_in_setup`, `standin_timeouts` | Stand-ins a test rejected only in the harness's setup (set `setup_failure` to detect it), or that ran out of time. Neither counts as the test noticing. |
| `known`, `known_but_clean` | The `[known]` table from the config (test → reason; `--fail-on` leaves these tests out), and the listed tests that no longer have any finding. |

`checkup.md` in the output folder has the full table. When suggesting fixes, propose test changes
that make each ignored probe noticed, e.g. compare stderr, check the exact exit code, or check
the content of the written file.

## Safety

Assay runs the project's tests many times, with programs that crash or misbehave on purpose.
Run it where the tests are safe to run, ideally in a sandbox or a container.
