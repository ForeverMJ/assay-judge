# fish shell: what its littlecheck tests can and cannot see

Subject: [fish shell](https://github.com/fish-shell/fish-shell) at `7a130db` (2026-12-19, fish 4.9.3), release build
(`cargo build --release`, rustc 1.90). Checkup date: 2026-12-21, assay 0.3.0. Configuration:
[`subjects/fish`](../subjects/fish).

The tests are the littlecheck scripts in `tests/checks/*.fish`, run one at a time by `tests/test_driver.py`, which
places the program under test as `%fish` in each `#RUN:` line and as `$fish` inside the scripts. Of the 215 scripts,
200 were given to assay: the ones that pass in a plain run here, minus `check-completions` and `complete` (slow).
198 of them pass when fish runs from assay's folder; `config-paths` and `invocation` do not (an artifact, see the
table). The 42 `tests/pexpects/*.py` tests were not run. The run took 15 min 17 s with `--jobs 2`, in the sandbox of
`subjects/sandbox.sh`. All findings below still hold on upstream master (`7517e1c`, 2026-12-20):
none of the files involved changed after `7a130db`.

## Four tests pass with a fish that does nothing

A program that exits 1 at once, without reading the script, passes four of the 198 tests, and so do the
exit-0 and echo-stdin stand-ins. Only the crash stand-in is caught. The suite as a whole rejects every stand-in,
and every one of the 198 tests started the program under test.

`threads`, `output-buffering`, `check-all-fish-files` and `__fish_tried_to_embed_manpages` have no `# CHECK` or
`# CHECKERR` line. littlecheck fails a test only when its output differs from the check lines, so any fish that
prints nothing passes them, including one that exits at once without reading the script. Each test is meant to
check something narrower than "prints nothing", and each can miss it:

- `threads.fish:3` is one command with 64 nested command substitutions. Its comment says "if not this HANGS!":
  the test is meant to catch a hang, and it does (the driver times out). A fish that stops early, or fails on the
  substitutions without a message, passes.
- `output-buffering.fish:10-15` starts `10 * min(nproc, 16)` copies of `$fish -c PAYLOAD` in the background, three
  times. A payload prints only when its check fails (`test $t = AB; or echo $t`, line 22-23). A fish whose `-c`
  does nothing passes: by hand, a wrapper that is the real fish except that `fish -c CMD` exits 0 at once passes.
- `check-all-fish-files.fish:10-12` runs `$fish -n` on every `.fish` file in the tree and counts failures in
  `fail_count`, but never prints the count (line 19: "No output is good output"). It relies on fish printing a
  syntax error. A fish whose `-n` rejects every file without a message passes: by hand, a wrapper that is the real
  fish except that `fish -n FILE` exits 1 passes, with all 1633 files rejected.
- `__fish_tried_to_embed_manpages.fish:7-13` prints only in the `case '*'` branch. A fish that does not reach the
  `switch` passes.

These are "does not crash or hang" tests by design, and they do catch a crash: the shell that runs the `#RUN:` line
prints "Segmentation fault" to stderr, and with no `# CHECKERR` line any stderr fails the test. The gap is the silent
failure. Kind: **test bug**, minor. A sentinel line at the end of each script closes it (see Proposed fixes).

## Other findings

| Finding | Tests | Kind |
|---|---|---|
| `check-all-fish-files` checks nothing after its first passing run in a tree | 1 | convention (documented trade-off) |
| The exit status of the fish under test is never checked by the harness | 186 of 197 | convention (open upstream question) |
| A crash instead of a clean failure is not noticed when the output still matches | 8 of 46: `command-not-found`, `expansion`, `fds`, `set`, `stack-overflow`, `switch`, `time`, `vars_as_commands` | follows from the row above |
| A different failure code (exit 1 → 2) is not noticed | 40 of 46 | follows from the row above |
| A corrupted file written by fish is not noticed | 32 of 33 | low value: the files are mostly side effects (history, universal variables) |
| Fail when fish runs from a folder outside the build tree: `config-paths`, `invocation` | 2 | artifact, excluded |
| Tests that never started the program | 0 | |

`status-command` shows n/a in every probe column: it fails behind any wrapper, so the probes say nothing about it.
`tmux-complete`, flaky under load in an earlier run, passed both baseline runs this time.

### check-all-fish-files checks nothing on a rerun

`check-all-fish-files.fish:6-8` passes `-newer tests/.last-check-all-files` to `find` when that stamp exists, and
lines 15-17 touch the stamp after a run with no failures. The stamp depends on the `.fish` files only, not on the
fish binary. By hand, in a copy of the tree: the first run checked 1633 files in 3.3 s; the second, with the same
fish, checked 0 files in 13 ms. A developer who changes the parser and reruns the tests in the same tree, or anyone
testing a different fish binary against the same tree, gets no syntax check of the shipped scripts.

This is deliberate. The commit that added it (`ddd0e28`, 2021, reverted and re-added as `8a07db8`) says the test
is meant for broken scripts in `share/`, not for parser breakage, which "is covered by all the other tests", and
that CI "start[s] with a blank slate each time". CI does use a fresh `actions/checkout` per job, and the stamp is
in `.gitignore:61`. So it does not affect CI. Kind: **convention**; mention, do not file. An optional change that keeps the speed-up but reruns after a rebuild
of fish is to honour the stamp only when it is newer than `$fish` (in the diff below; by hand, 1633 files are checked
again after `touch`ing the fish binary, 0 otherwise).

### The exit status of fish is never checked

littlecheck has four directives (`RUN`, `REQUIRES`, `CHECK`, `CHECKERR`, `littlecheck.py:27-34`). It compares stdout
and stderr with the check lines and reads the exit status only to report a missing command (127/126, lines 518-521)
and to annotate a failure that already happened with the signal name (line 544). 186 of 197 tests passed with the
status of fish inverted. The 11 that noticed (`basic`, `default-setup-path`, `init-unreadable-config-paths`,
`no-execute`, `noshebang`, `rc-returned`, `return`, `set`, `signal`, `status-value`, `symlinks-not-overwritten`)
mostly run a nested fish (`$fish`, or `$FISH` in `set`) and print or test its `$status` themselves.

Example, `stack-overflow.fish`: it checks the stderr lines only (line 16 onwards). The real fish exits 1 on it. By hand,
a wrapper that runs the real fish and then kills itself with SIGABRT (status 134) whenever fish fails still passes,
and so does a wrapper that swaps exit status 0 and 1. The abort is not caught even through stderr: fish writes 263
stderr lines, the test has 264 `#CHECKERR: {{.*}}`-style lines, and the shell's "Aborted (core dumped)" line is
taken by the last catch-all.

Kind: **convention** of littlecheck, already reported:
[ridiculousfish/littlecheck#15](https://github.com/ridiculousfish/littlecheck/issues/15) "Success is reported if test
exits non-zero" (2025-08, open; a fish maintainer replied "yeah this seems weird, I guess we could change that").
Not filed again here. Changing it would need a status directive or a default of "exit 0 unless declared", and a
pass over the tests that exit non-zero on purpose.

## Reproduce

```sh
. subjects/env.sh
export FISH_SRC=$SUBJECTS/fish-shell          # clone at 7a130db, cargo build --release
rm -f $FISH_SRC/tests/.last-check-all-files
assay check subjects/fish/checkup.toml --out out/fish --jobs 2     # about 15 minutes
subjects/fish/repro.sh $FISH_SRC                                    # the by-hand reproductions, then with the fix
```

`repro.sh` works on a copy of the sources, so the checkout's stamp file is left alone. Its output here:

```
== tests as they are
exit1     threads                          passes
exit1     output-buffering                 passes
exit1     check-all-fish-files             passes
exit1     __fish_tried_to_embed_manpages   passes
exit1     math                             fails
no-c      output-buffering                 passes
reject-n  check-all-fish-files             passes
real      threads                          passes
real      output-buffering                 passes
real      check-all-fish-files             passes
real      __fish_tried_to_embed_manpages   passes
abort     stack-overflow                   passes
invert    stack-overflow                   passes
invert    status                           passes
real fish on stack-overflow.fish exits 1
check-all-fish-files, run 1 in the same tree: 1633 files checked
check-all-fish-files, run 2 in the same tree: 0 files checked
== with tests-fix.diff
exit1     threads                          fails
exit1     output-buffering                 fails
exit1     check-all-fish-files             fails
exit1     __fish_tried_to_embed_manpages   fails
exit1     math                             fails
no-c      output-buffering                 fails
reject-n  check-all-fish-files             fails
real      threads                          passes
real      output-buffering                 passes
real      check-all-fish-files             passes
real      __fish_tried_to_embed_manpages   passes
```

## Proposed fixes

[`subjects/fish/tests-fix.diff`](../subjects/fish/tests-fix.diff), against `7a130db` (applies to master unchanged):

- `threads`, `__fish_tried_to_embed_manpages`: add `echo done` and `# CHECK: done` at the end.
- `check-all-fish-files`: print the count, `echo files that failed: $fail_count` with
  `# CHECK: files that failed: 0`. Optionally, use the stamp only when it is newer than `$fish`.
- `output-buffering`: each payload also prints `ok` when it succeeds; `run-concurrently` collects the output
  and prints `all ok` only when there are exactly `n` lines and all are `ok`; one `# CHECK: all ok` after each
  of the three calls.

```diff
--- a/tests/checks/threads.fish
+++ b/tests/checks/threads.fish
@@ -1,3 +1,6 @@
 #RUN: %fish %s
 # Check we can handle more than 64 threads (if not this HANGS!):
 true (true  (true ... )))
+
+echo done
+# CHECK: done
--- a/tests/checks/check-all-fish-files.fish
+++ b/tests/checks/check-all-fish-files.fish
@@ -6 +6,2 @@
-if test -f $timestamp_file
+# Skip unchanged files only if the fish under test is older than the last check.
+if test -f $timestamp_file; and test $timestamp_file -nt $fish
@@ -19 +20,2 @@
-# No output is good output
+echo files that failed: $fail_count
+# CHECK: files that failed: 0
--- a/tests/checks/output-buffering.fish
+++ b/tests/checks/output-buffering.fish
 function run-concurrently
-    for i in (seq (math "10 * min($nproc, 16)"))
-        $fish -c $argv[1] &
+    set -l n (math "10 * min($nproc, 16)")
+    set -l out (
+        for i in (seq $n)
+            $fish -c "$argv[1]; and echo ok" &
+        end
+        wait
+    )
+    if test (count $out) -eq $n; and not string match -qv ok -- $out
+        echo all ok
+    else
+        echo expected $n times ok, got: $out
     end
-    wait
 end
 (and "# CHECK: all ok" after each of the three run-concurrently calls)
```

With the diff applied, all four tests pass on the real fish (`output-buffering` three times in a row), and each fails
with the stand-in that does nothing and with the matching wrapper above (`fish -c` does nothing; `fish -n` rejects
silently). The `__fish_tried_to_embed_manpages` and `threads` sentinels catch only a fish that stops early; they do
not make those tests stronger in any other way.

Nothing was filed upstream.
