# zstd: what its CLI tests cannot see

Subject: [zstd](https://github.com/facebook/zstd) (now github.com/meta/zstd), `dev` at `6b69fd7` (2026-12-18; `zstd --version` says v1.6.0), built with `make zstd` and `make -C tests datagen`. The judge is the CLI test suite, `tests/cli-tests` with its runner `run.py`: 78 tests. Checkup date: 2026-12-21, with assay 0.3.0 and `--jobs 2`. Configuration: [`subjects/zstd`](../subjects/zstd).

On 2026-12-21 upstream `dev` was still at `6b69fd7`, so everything below holds on the current code. No existing upstream issue or pull request reported any of it. Reported on 2026-12-21 as [meta/zstd#5225](https://github.com/meta/zstd/issues/5225).

All 78 tests pass on the real zstd, and the suite as a whole rejects every stand-in. The problems are in single tests.

## The regression test for the Frame_Content_Size fix passes without the fix

`decompression/reserved-content-size.sh` came with commit `d470a45` ([#5114](https://github.com/meta/zstd/pull/5114)). That commit makes zstd reject frames that declare a content size of 2^64-1 or 2^64-2. The test passes on a zstd built with the decoder change reverted. It also passes with the stand-in that always exits 0 and with the stand-in that copies stdin to stdout.

The four checks are written like this (lines 16-19):

```sh
zstd -t reserved-size.zst && die "Must fail" ||:
```

`die` is a script in `cli-tests/bin` that prints and exits 1. If zstd wrongly accepts the frame, `die` runs and fails, and then `||:` turns that failure into success. The line can never fail. The test has no stderr expectation, so the missing error message is not caught either.

`dictionaries/tiny-dictionary.sh:16` (from `9238c01`) has the same line. A zstd whose `-t` always reports success passes that test.

Three older tests use the same construct: `dictionaries/dictionary-mismatch.sh:28-29`, `decompression/pass-through.sh:57` and `compression/levels.sh:62-63`. They have `.stderr.exact` files, which catch the missing error message instead. This was checked by hand for `dictionary-mismatch.sh` and `levels.sh`, but not for `pass-through.sh`.

## Other findings

| Finding | Tests | Kind |
|---|---|---|
| A guard skips the security tests when `zstd --version` does not say `(64-bit)`. A zstd that crashes or exits 1 on every call passes them | 9 pass with every stand-in: `file-handling/{create,dst-rm,recursive-source,search-only,sigint,source-rm,source-size}-parent-race.sh`, `recursive-readdir.sh`, `source-identity.sh`. The race sections of 3 more are skipped the same way: `concat-`, `mtime-`, `same-file-parent-race.sh` | test bug (minor) |
| Any non-zero exit counts as "error detected", so a crash counts too | `decompression/detectErrors.sh` passes with the exit-1 and crash stand-ins | test bug |
| The gzip guard runs `gzip` with no arguments, so a zstd whose gzip mode fails skips the gzip checks. The `--no-name` checks cannot fail | `compression/gzip-compat.sh` passes with the exit-1 and crash stand-ins. `compression/basic.sh` has the same guard | test bug |
| `zstd -h` has not listed `--format=` since April 2022, so the loop over gzip, lz4, xz and lzma never runs | `compression/format.sh` passes with the exit-0 and echo stand-ins | test bug |
| `run.py` ignores stdout and stderr unless a `.exact` or `.glob` file exists, while its README says they must be empty | 23 of the 24 tests that did not notice lost stdout, and 16 of the 21 that did not notice lost stderr, have no such file | convention |
| Pass with the exit-0 and echo-stdin stand-ins, not examined further | `compress-literals`, `compression/golden`, `long-distance-matcher`, `row-match-finder`, `stream-size`, `decompression/golden`, `skippable-overlap`, `dict-builder/empty-input`, `dictionaries/golden` | not examined |

Probes (each count is out of the tests in which that change was actually made):

| Change made to the real zstd | Tests that did not notice |
|---|---:|
| stdout dropped | 24 of 57 |
| stderr dropped | 21 of 71 |
| exit status inverted | 4 of 78 |
| a failure's exit code changed | 23 of 35 |
| a failure turned into a crash | 11 of 35 |
| a written file corrupted | 17 of 63 |

The exit-code and crash rows follow from the suite's style. In 58 lines across 15 test files, an expected failure is written as `cmd && die`, which accepts any non-zero status. `detectErrors.sh`, `tiny-dictionary.sh` and `reserved-content-size.sh` are among the tests that ignored a crash. The other tests in these rows were not examined one by one.

### The 64-bit guard (9 tests vacuous, 3 partly)

Each of the 12 `file-handling` tests that load an `LD_PRELOAD` interposer begins its race section with these lines:

```sh
[ -z "${EXEC_PREFIX:-}" ] || exit 0
[ "$(uname -s)" = Linux ] || exit 0
[ "$(getconf LONG_BIT)" = 64 ] || exit 0
zstd --version | grep -Fq '(64-bit)' || exit 0
```

The last line is line 9 in eight of the tests, line 11 in `search-only-parent-race.sh`, and lines 86, 19 and 28 in `concat-`, `mtime-` and `same-file-parent-race.sh`. These tests were added between 2026-11-16 and 2026-12-04 and cover path races (TOCTOU) and readdir errors.

The skip is intended, because CI also runs the CLI tests on `-m32` builds and under qemu. But `run.py` has no "skipped" result, so a skip counts as a pass. The guard also skips whenever the expected text is missing. A zstd whose `--version` crashes, fails or changes its banner therefore disables all 12 race sections, and the suite still reports `PASSED`.

On the real build the race sections do run: a wrapper that logs each call counted 135 zstd calls across the 9 tests. With a zstd whose banner merely omits `(64-bit)`, the 12 tests pass after one call each, apart from the portable halves of the 3 partly guarded tests.

This is a test bug only in a mild sense. A broken zstd fails other tests anyway. The real cost is a banner change that turns off the security tests without anyone noticing.

### detectErrors.sh

```sh
for file in "$GOLDEN_DIR"/*; do
    zstd -t $file && die "should have detected an error"     # line 8
done
```

This loops over the 7 files in `tests/golden-decompression-errors/`. The real zstd exits 1 on each of them. A zstd that crashes with SIGSEGV on every `-t` also passes, because stderr is not checked.

The same blind spot applies to the sanitizer CI job, `uasan-test-cli-tests` ([#4930](https://github.com/meta/zstd/pull/4930)). ASan and UBSan exit with status 1 by default (checked with a toy program), so a memory error caught on these files looks like a clean rejection. The status check proposed below does not change that; the job would also need, for example, `ASAN_OPTIONS=exitcode=66`.

### gzip-compat.sh and basic.sh

```sh
if $(command -v $ZSTD_SYMLINK_DIR/gzip); then                 # gzip-compat.sh:9, basic.sh:28
    ...
    $ZSTD_SYMLINK_DIR/gzip -n file           ; grep -qv file file.gz  ; ...   # gzip-compat.sh:14
    $ZSTD_SYMLINK_DIR/gzip --no-name file    ; grep -qv file file.gz  ; ...   # :15
    $ZSTD_SYMLINK_DIR/gzip -c --no-name file | grep -qv file                  # :16
```

The guard came with [#3509](https://github.com/meta/zstd/pull/3509), which fixed [#3501](https://github.com/meta/zstd/issues/3501): the tests failed on builds without zlib. `command -v` always succeeds, because `run.py` creates the link. The `$(...)` therefore runs the link as a command, with no arguments and stdin from `/dev/null`. The 20 bytes of gzip output go to the test's stdout, which is not checked.

The body runs only if that call succeeds. So the guard does skip on builds without zlib, but it skips just as well when gzip mode is broken.

`grep -qv file` succeeds when any line does not contain `file`, so the three `--no-name` checks cannot fail. A zstd whose gzip mode ignores `-n` and stores the name passes the test. This was tried with GNU gzip standing in. The real zstd never stores a name, so these checks only matter if that changes.

### format.sh

`zstd_supports_format` (`common/format.sh:7`) runs `zstd -h | grep -- "--format=$1"`. Since [#3094](https://github.com/meta/zstd/pull/3094) (merged 2022-04-05), `-h` prints the short help, which has no `--format` line; the full help is `-H`. As a result `compression/format.sh:11` skips every format, and the test checks only `--format=zstd`.

A wrapper that logged each call saw no `--format=gzip` call. The open [#4578](https://github.com/meta/zstd/pull/4578) adds `zlib` to the same loop, so that part would never run either.

### Output not checked by default (convention)

`run.py:385-393` treats output with no `.exact` or `.glob` file as "ignored". Two places still describe the old rule, that output must then be empty: `tests/cli-tests/README.md:82` and the docstring at `run.py:369-370`.

The change was deliberate. Commit `3c21522` (2023-01, "ignore stderr message by default") made it, but its message mentions only stderr, and the `.strict` file it introduces for strict checking does not exist in `run.py`. A test that prints text on stdout and stderr, with no expectation files, passes. This explains most of the stdout and stderr counts. Only the documentation is worth correcting.

### Excluded (this machine)

`compression/levels.sh` needs more than 4 GiB of address space per command, which is assay's default limit. The configuration sets `command_memory_gib = "none"`.

## Reproduction

`sh subjects/zstd/repro.sh` (needs `ZSTD_SRC`) runs the affected tests against small shell wrappers around the real zstd. It runs them first as they are, then with `subjects/zstd/test-fixes.patch`:

```text
real             as is: 15 of 15 (208 calls) fixed: 15 of 15 (216 calls)
reserved-ok      as is: 1 of 1 (7 calls)     fixed: 0 of 1 (4 calls)
t-ok             as is: 1 of 1 (8 calls)     fixed: 0 of 1 (8 calls)
crash            as is: 9 of 9 (9 calls)     fixed: 0 of 9 (18 calls)
banner           as is: 9 of 9 (9 calls)     fixed: 9 of 9 (135 calls)
segv-on-t        as is: 1 of 1 (7 calls)     fixed: 0 of 1 (1 calls)
no-gzip          as is: 2 of 2 (30 calls)    fixed: 0 of 2 (35 calls)
gzip-keeps-name  as is: 1 of 1 (10 calls)    fixed: 0 of 1 (8 calls)
no-format-gzip   as is: 1 of 1 (8 calls)     fixed: 0 of 1 (6 calls)
```

`reserved-ok` accepts the two reserved-size frames. `t-ok` reports success for every `-t`. `banner` drops `(64-bit)` from `--version`. `segv-on-t` crashes on `-t`. `no-gzip` fails when called as `gzip`. `gzip-keeps-name` is GNU gzip with `-n` ignored. `no-format-gzip` fails on `--format=gzip`.

To see the headline finding against real code, build zstd with the decoder part of `d470a45` reverted, `git show d470a45 -- lib/decompress/zstd_decompress.c | patch -R -p1`. That zstd accepts `reserved-size.zst` (`zstd -t` exits 0), and `reserved-content-size.sh` passes. With the fix applied to the test, it fails.

The checkup itself is `assay check subjects/zstd/checkup.toml --jobs 2` and takes about 4 minutes. A rerun with this configuration gave exactly the same summary as the run the numbers above come from: the same vacuous tests, stand-in results and probe lists.

## Proposed fixes

All in the tests, 18 files, in [`subjects/zstd/test-fixes.patch`](../subjects/zstd/test-fixes.patch). With it, all 18 affected tests still pass on the real zstd, and every wrapper above is rejected. On a build with `HAVE_ZLIB=0 HAVE_LZMA=0 HAVE_LZ4=0`, `format.sh`, `gzip-compat.sh`, `basic.sh` and `detectErrors.sh` still pass, because they skip as intended.

```diff
--- a/tests/cli-tests/decompression/reserved-content-size.sh      (same for tiny-dictionary.sh:16)
-zstd -t reserved-size.zst && die "Must fail" ||:
+if zstd -t reserved-size.zst; then die "Must fail"; fi
--- a/tests/cli-tests/file-handling/*-parent-race.sh, recursive-readdir.sh, source-identity.sh
-zstd --version | grep -Fq '(64-bit)' || exit 0
+if zstd --version | grep -Fq '(32-bit)'; then exit 0; fi
--- a/tests/cli-tests/decompression/detectErrors.sh
-    zstd -t $file && die "should have detected an error"
+    status=0
+    zstd -t "$file" || status=$?
+    [ "$status" -eq 1 ] || die "$file: expected exit status 1, got $status"
--- a/tests/cli-tests/common/format.sh
-	zstd -h | grep > $INTOVOID -- "--format=$1"
+	zstd -H | grep > $INTOVOID -- "--format=$1"
--- a/tests/cli-tests/compression/gzip-compat.sh                   (basic.sh: the guard only)
+. "$COMMON/format.sh"
-if $(command -v $ZSTD_SYMLINK_DIR/gzip); then
+if zstd_supports_format gzip; then
-    $ZSTD_SYMLINK_DIR/gzip -n file           ; grep -qv file file.gz  ; $ZSTD_SYMLINK_DIR/gzip -d file.gz
+    $ZSTD_SYMLINK_DIR/gzip -n file
+    if grep -q file file.gz; then die "gzip -n stored the file name"; fi
+    $ZSTD_SYMLINK_DIR/gzip -d file.gz
     (likewise for --no-name and -c --no-name)
```

The 64-bit guard now skips only when the build says it is 32-bit. A zstd that cannot print its version then fails the test instead of skipping it. The skip itself was tried only with a wrapper whose banner says `(32-bit)`, which skipped as intended; no real 32-bit build was available here.

Two changes outside the patch would also help. One is a "skipped" result in `run.py`, for example exit code 77 as in Automake, so that skips are visible. The other is to correct the README and docstring about the default for output.
