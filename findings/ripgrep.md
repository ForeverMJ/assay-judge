# ripgrep: what its integration tests accept as a failure

Subject: [ripgrep](https://github.com/BurntSushi/ripgrep) at `3e85c6c` (2026-11-24, ripgrep 16.0.0 plus one commit), the integration tests in `tests/tests.rs` run one at a time against the debug `rg`, built with `--features pcre2` (as upstream CI does) and rustc 1.96 in the `rust:1.96-bookworm` image. Checkup date: 2026-12-21, assay 0.3.0. `3e85c6c` was still the head of upstream master on that date, so everything below holds there. Configuration: [`subjects/ripgrep`](../subjects/ripgrep).

All 386 tests pass on the real `rg`, twice each, and the suite as a whole rejects every stand-in.

## A crash counts as an expected failure in 58 tests

ripgrep's man page documents three exit statuses: 0 when a match was found, 1 when no match was found and no error occurred, and 2 when an error occurred ("EXIT STATUS" in `crates/core/flags/doc/template.rg.1`). Two test helpers in `tests/util.rs` accept any status that is not success:

- `TestCommand::assert_err` (line 340) checks only `o.status.success()`. It is called 61 times in 52 tests; one of them, `feature::f362_u64_to_narrow_usize_overflow`, is compiled on 32-bit targets only.
- `TestCommand::assert_non_empty_stderr` (line 384) checks `o.status.success() || o.stderr.is_empty()`. It is used by 7 tests.

So these tests also pass when `rg` dies from a signal, or exits 101 as a Rust panic does in a debug build. (The `release-lto` profile used for release binaries sets `panic = "abort"`, where a panic is a SIGABRT.) The helper next to them, `assert_exit_code` (line 363), calls `status.code().unwrap()`, so it already rejects a signal; it is called 51 times.

The crash probe made the real `rg` die from SIGSEGV instead of exiting with a failure code in 87 tests; 58 of them still passed. These 58 are exactly the 51 tests that call `assert_err` and run on this platform plus the 7 that call `assert_non_empty_stderr`. For example, `misc::ignore_git` creates a `.gitignore` that ignores the only file, runs `rg Sherlock` and calls `assert_err()`. The real `rg` exits 2 ("No files were searched, ..."); an `rg` that crashed at that point would pass.

**Classification: test bug** in the two helpers. The fix below is one line in each and keeps their meaning (fail with 1 or 2, either one).

That the helpers do not tell 1 from 2 is a **convention**: tests that care about the status use `assert_exit_code`, as in `feature::f948_exit_code_*` and `regression::r1159_exit_status`. It is still weaker than the documented contract. The exit-code probe (status n becomes n + 1) went unnoticed in the same 58 tests. One of them says otherwise in its name: `regression::r483_non_matching_exit_code` runs `rg --quiet --files --glob '*.py'` in a folder holding only `file.rs` and calls `assert_err()`. The real `rg` exits 1; the test also accepts 2, 3 or a crash.

## Other findings

| Finding | Tests | Classification |
|---|---|---|
| `max_bytes::max_bytes_binary_quick` checks only exit 0. Its comment says "we still see that it is a binary match", but the output is not read: it passes with the exit-0 and echo stand-ins, with stdout dropped, and with an `rg` that has binary detection turned off and prints `HEADER Sherlock`. | 1 | test bug |
| Did not notice the program's error messages disappearing | 48 of 57 in which `rg` wrote any: 25 check only `assert_exit_code`, 21 only `assert_err`, 2 `assert_err` and stdout. E.g. `input::in_non_existing_file` runs `rg match --in does_not_exist` and checks only exit 2. | convention: the tests check status, not wording |
| Did not notice standard output disappearing | 5 of 301: `max_bytes::max_bytes_binary_quick` (above), and four tests that are about the exit status or a thread count, which the output does not show (`feature::f948_exit_code_match`, `regression::r1159_exit_status`, `feature::f3317_ripgrep_threads_env`, `feature::f3317_ripgrep_threads_cli_overrides_env`) | convention, except the first |
| Pass with at least one stand-in | 53. Most are negative tests whose right answer is what a trivial program does, e.g. `misc::quiet` (passes with the exit-0 stand-in, since `-q` prints nothing) and the `assert_err` tests (exit 1 stand-in). | convention |
| Did not notice an inverted exit status | 0 of 382 | |
| Pass with every stand-in, and never started the program | `misc::compressed_brotli`, `misc::compressed_lz4`, `misc::compressed_zstd`, `regression::r3382_truncated_zstd` | artifact |

The last four begin with `if !cmd_exists("zstd") { return; }` (or `brotli`, `lz4`), and those tools are not installed on the checkup machine. Upstream CI installs them (`ci/ubuntu-install-packages`), so this says nothing about the suite there. The early return is silent: libtest reports the four as `ok`, not `ignored`, so on a machine without the tools a skipped test is counted as passed.

`rg` writes no files in these tests, so the files probe had nothing to change.

## Reproduction

`subjects/ripgrep/repro.sh SRC` runs single tests against the real `rg` behind wrappers placed through `CARGO_BIN_EXE_rg`, which `Dir::bin()` reads at run time. At `3e85c6c`:

```text
segv      misc::ignore_git                              passes
panic     misc::ignore_git                              passes
segv      regression::r483_non_matching_exit_code       passes
segv      misc::max_filesize_parse_error_length         passes
text      max_bytes::max_bytes_binary_quick             passes
nostderr  input::in_non_existing_file                   passes
```

`segv` runs the real `rg` and then sends itself SIGSEGV if the status was not 0; `panic` exits 101 instead; `text` adds `--text`; `nostderr` drops stderr. With the fix applied, the first five lines read `fails`, and the last still `passes`.

## Prior work

No existing upstream issue or pull request was found about these helpers or tests (searches of BurntSushi/ripgrep issues and PRs on 2026-12-21 for `assert_err`, `assert_exit_code`, `max_bytes_binary_quick`, `cmd_exists` and related terms). Reported on 2026-12-21 as [BurntSushi/ripgrep#3675](https://github.com/BurntSushi/ripgrep/issues/3675).

## Proposed fixes

[`subjects/ripgrep/tests-fix.diff`](../subjects/ripgrep/tests-fix.diff), against `3e85c6c`:

```diff
 pub fn assert_err(&mut self) {
     let o = self.raw_output();
-    if o.status.success() {
+    if !matches!(o.status.code(), Some(1) | Some(2)) {

 pub fn assert_non_empty_stderr(&mut self) {
     let o = self.cmd.output().unwrap();
-    if o.status.success() || o.stderr.is_empty() {
+    let failed = matches!(o.status.code(), Some(1) | Some(2));
+    if !failed || o.stderr.is_empty() {

 rgtest!(r483_non_matching_exit_code, ...
-    cmd.assert_err();
+    cmd.assert_exit_code(1);

 rgtest!(max_bytes_binary_quick, ...
-    cmd.arg("--max-bytes=64").arg("Sherlock").arg("bin").assert_exit_code(0);
+    let expected = "\
+binary file matches (found \"\\0\" byte around offset 16)
+";
+    cmd.arg("--max-bytes=64").arg("Sherlock").arg("bin");
+    eqnice!(expected, cmd.stdout());
```

(the diff file also updates the two panic messages). Built in `rust:1.96-bookworm` with `--features pcre2`, all 386 tests pass on the real `rg`, and all 58 tests that ignored the crash probe now reject the `segv` and `panic` wrappers. A checkup of the patched suite (crash, exit-code and stdout probes only) gives: crash unnoticed in 0 of 87 (was 58), exit code n + 1 unnoticed in 24 of 87 (was 58; these are the tests where 1 and 2 are both still accepted), stdout lost unnoticed in 4 of 301 (was 5). The `max_bytes_binary_quick` comment also promises that `rg` exits "quickly without scanning the entire file"; the fix does not check that, since the output does not show it.
