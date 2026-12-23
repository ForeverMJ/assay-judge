# uutils coreutils: what GNU's tests can and cannot see

Subject: [uutils coreutils](https://github.com/uutils/coreutils) at `412a009` (2026-12-20), `sort` and `wc`, debug build with rustc 1.90. uutils accepts its utilities by running GNU coreutils' own test scripts against them. The tests are those of GNU coreutils 9.12, the version uutils' `util/fetch-gnu.sh` pins, with the uutils patches that touch them (`tests_sort_merge.pl.patch`, `error_msg_uniq.diff`). Checkup date: 2026-12-21, assay 0.3.0. Configurations: [`subjects/uutils-gnu`](../subjects/uutils-gnu).

Each test runs on its own, in GNU's test environment, with the uutils program first on `PATH` and every other utility taken from the system. The checkups cover 22 of the 27 `tests/sort` scripts (the other five skip or need valgrind here) and all 9 `tests/wc` scripts. All 31 pass on uutils. The suites as a whole reject every stand-in.

uutils CI reports PASS for every test named below: in coreutils-tracking's `aggregated-result.json` (updated 2026-12-12) and in the test logs of GnuTests run 50687159034 on `main` (`6a574fb`, 2026-12-20). All six test files are unchanged in GNU's current master (`1fb568b`, 2026-12-20), except for a cleanup line in `sort-spinlock-abuse.sh` that does not affect the finding.

## wc-nbsp passes on a uutils wc that gets its subject wrong

`tests/wc/wc-nbsp.sh` checks that `wc -w` treats non-breaking spaces as word separators, as GNU wc has done since 8.31. Every check sits behind a guard that asks the program under test whether to run it (lines 25-32):

```sh
check_word_sep() {
  char="$1"
  # Use -L to determine whether NBSP is printable.
  # FreeBSD 11 and OS X treat NBSP as non printable ?
  if test "$(env printf "=$char=" | wc -L)" = 3; then
    test $(env printf "=$char=" | wc -w) = 2 || fail=1
  fi
}
```

If `wc -L` prints anything other than 3, the word count is not checked and the test passes. So it passes with every stand-in (exit 0, exit 1, crash, echo stdin), and with uutils wc it skips the two checks that uutils fails. uutils decides the encoding from the locale's name, treats every byte above 0x7F in a single-byte locale as an invalid character of width 0, and counts it as part of a word:

| Locale, character | GNU wc 9.12 `-L` / `-w` | uutils wc `-L` / `-w` | Check run on uutils? |
|---|---|---|---|
| en_US.iso8859-1, `\xA0` | 3 / 2 | 2 / **1** | no |
| ru_RU.KOI8-R, `\x9A` | 3 / 2 | 2 / **1** | no |
| en_US.UTF-8, ` ` ` ` ` ` ` ` ` ` | 3 / 2 | 3 / 2 | yes |
| en_US.UTF-8, `⁠` | 2 / 2 | 2 / 2 | no (on GNU either) |

`printf '=\xA0=' | LC_ALL=en_US.iso8859-1 wc -w` prints 2 with GNU wc and 1 with uutils wc; the KOI8-R case is the same. This is the behaviour GNU's test was written to pin down: before 8.31, GNU wc also printed 1. The guard turns the uutils bug into a pass. uutils CI generates `en_US` and `ru_RU.KOI8-R` (GnuTests.yml), so these branches probably run there too, but its log keeps only the PASS line.

The guard is also too strict for GNU itself. It tests display width, not printability: U+2060 WORD JOINER has width 0 in glibc, so the `⁠` check never runs on glibc systems. And if none of the three locales is installed, the test runs no check at all and reports PASS rather than SKIP.

**History.** The guard was added in 2019 ([16358bc](https://github.com/coreutils/coreutils/commit/16358bc19c), [a971cd4](https://github.com/coreutils/coreutils/commit/a971cd4ff7)) because FreeBSD and macOS treat NBSP as unprintable, and GNU wc then counted words only on printable characters ([discussion](https://lists.nongnu.org/archive/html/coreutils/2019-03/msg00021.html)). GNU 9.5 changed that ("wc no longer fails to count unprintable characters as parts of words", NEWS): `in_word2` now depends only on `c32isspace` and `c32isnbspace`, so printability no longer affects `-w`. The guard has been unneeded since 9.5. It is a bug in GNU's test, not only a weakness for uutils.

## Other findings

| Test | What assay found | What the test was written to catch | Classification |
|---|---|---|---|
| `sort/sort-unique-segv.sh` | Passes with the exit-0 stand-in; ignores dropped stdout and corrupted files | A segfault in parallel `sort -u` (2010, [a5207bb](https://github.com/coreutils/coreutils/commit/a5207bb139)). It compares `sort --parallel=1 -u` with `sort --parallel=2 -u -S 10b` (lines 43-46), so a sort that prints nothing passes | By design. `sort -u` output is checked by `sort-unique.sh` and `sort.pl` |
| `wc/wc-cpu.sh` | Passes with exit 0 and echo; ignores dropped stdout, stderr, corrupted files | Accelerated and plain line counting giving different answers (2025, [7bd3839](https://github.com/coreutils/coreutils/commit/7bd3839cda)). It compares `wc -l` with itself under three `GLIBC_TUNABLES` settings (lines 29-40) | By design. uutils honours `GLIBC_TUNABLES` too (`wc --debug` says so), so it compares two real code paths |
| `sort/sort-spinlock-abuse.sh` | Passes with exit 0 and echo; ignores dropped stdout, corrupted files | Parallel sort spinning at 100% CPU while blocked on output (2010, [fbb47bf](https://github.com/coreutils/coreutils/commit/fbb47bf424)). Checks only that `sort --parallel=2 in > fifo` exits 0 under `ulimit -t 7` (line 46) | By design |
| `wc/wc-parallel.sh` | Passes with exit 0, exit 1 and echo; ignores dropped stdout and the exit status | Interleaved output from concurrent wc processes (2009, [11dc001](https://github.com/coreutils/coreutils/commit/11dc0016bb)). Fails only on lines that are not `0 0 0 …`, or on stderr (lines 31-34). wc runs under `xargs` in a pipeline, so its status is lost, and no output passes | By design |
| `sort/sort-month.sh` | Ignores an inverted exit status | Month order in fr_FR, fr_FR.UTF-8 and ja_JP.utf8 (2010). sort runs in the middle of a pipeline (lines 28-30), so its status is never seen. The output check is strong: every stand-in fails | By design, minor gap. Not worth a report on its own |

Probe results not examined further: in the sort checkup, 4 of 20 tests did not notice lost stdout, 4 of 9 lost error messages, 2 of 22 an inverted exit status, and 2 of 20 a corrupted file. In the wc checkup, the figures were 3 of 9, 2 of 3, 2 of 9 and 1 of 7. With GNU's own programs in place of uutils', every wc test passes, and every sort test except `sort-merge.pl`, which uutils' patch adapts to uutils' messages. The configurations in `subjects/uutils-gnu` reproduce both checkup tables exactly.

## Reproduction

`subjects/uutils-gnu/run-gnu-test.sh TEST BIN` runs one GNU test with the `sort` or `wc` in `BIN` first on `PATH` (setup in [`subjects/README.md`](../subjects/README.md)). The results below are by hand, with `GNU_SRC` and `UUTILS_LOCPATH` set:

| Test | `/bin/true` | `/bin/false` | GNU 9.12 | uutils | Other |
|---|---|---|---|---|---|
| `wc/wc-nbsp.sh` | pass | pass | pass | pass | GNU wc with `POSIXLY_CORRECT=1` (NBSP inside words, as before 8.31): fail. The same, plus `-L` printing nothing: **pass** |
| `sort/sort-unique-segv.sh` | **pass** | | pass | pass | |
| `sort/sort-spinlock-abuse.sh` | **pass** | | | pass | |
| `wc/wc-cpu.sh` | **pass** | fail | pass | pass | |
| `wc/wc-parallel.sh` | **pass** | **pass** | pass | pass | |
| `sort/sort-month.sh` | fail | | pass | pass | GNU sort 9.12, then `exit 2`: **pass** |

```sh
mkdir -p bin && ln -s /bin/true bin/wc
subjects/uutils-gnu/run-gnu-test.sh wc/wc-nbsp.sh bin; echo $?      # 0
printf '=\xA0=' | LC_ALL=en_US.iso8859-1 $UUTILS_SRC/target/debug/wc -w   # 1 (GNU: 2)
```

## Proposed fixes / where to report

**wc-nbsp.sh: GNU test bug; report to bug-coreutils@gnu.org (not reported yet).** Drop the guard. It has been unneeded since 9.5:

```diff
--- a/tests/wc/wc-nbsp.sh
+++ b/tests/wc/wc-nbsp.sh
@@ -22,13 +22,11 @@
 # Before coreutils 8.31 nbsp was treated as part of a word,
 # rather than a word delimiter
 
+# Since coreutils 9.5 wc counts unprintable characters as parts of words,
+# so whether NBSP is printable no longer matters.
 check_word_sep() {
   char="$1"
-  # Use -L to determine whether NBSP is printable.
-  # FreeBSD 11 and OS X treat NBSP as non printable ?
-  if test "$(env printf "=$char=" | wc -L)" = 3; then
-    test $(env printf "=$char=" | wc -w) = 2 || fail=1
-  fi
+  test "$(env printf "=$char=" | wc -w)" = 2 || fail=1
 }
```

With this change the test passes with GNU wc 9.12 (and the system's GNU wc 9.4), and fails with `/bin/true`, `/bin/false`, both `POSIXLY_CORRECT` fakes, and **uutils wc**. It runs the `⁠` check on glibc, which GNU passes. Not tried: FreeBSD and macOS, the platforms the guard was added for. A follow-up could have the test call `skip_` when none of its locales exists, so that it does not report PASS after running nothing.

**uutils wc in single-byte locales: reported on 2026-12-21 as [uutils/coreutils#17706](https://github.com/uutils/coreutils/issues/17706).** `wc -w` does not treat NBSP (`\xA0` in ISO-8859-1, `\x9A` in KOI8-R) as a separator, and `-L` gives width 0 to printable non-ASCII characters (`printf 'caf\xe9\n' | LC_ALL=en_US.iso8859-1 wc -L`: GNU 4, uutils 3). Both come from `locale_encoding()` (`src/uucore/src/lib/features/i18n/charmap.rs`), which returns `SingleByte`, and from `wc` decoding its input only as UTF-8. With the fixed test, uutils CI would show this as a failure. A search of uutils issues for wc with NBSP, ISO-8859, latin1, KOI8 or single-byte locales found no report, and a web search of debbugs and the bug-coreutils archive found none about the guard. A uutils contributor has reproduced it on `main`.

The C locale differs too. GNU 9.7 and later count a lone `\xA0` as a separator in the C and POSIX locales unless `POSIXLY_CORRECT` is set (`printf '=\240=' | LC_ALL=C wc -w`: 2 with GNU 9.7 and 9.12, 1 with 9.4 and with uutils). In GNU this comes from gnulib, whose `mbrtoc32` returns such a byte as its own value in the C locale; glibc's `btowc(0xA0)` is `WEOF` there. Details in [a comment on #17706](https://github.com/uutils/coreutils/issues/17706#issuecomment-7991865652). `wc-nbsp.sh` does not test the C locale.

The other five are by design: each targets one past crash, hang or race, and other tests check the output. As acceptance tests for a reimplementation, they add nothing against a program that prints nothing (sort-unique-segv, sort-spinlock-abuse, wc-cpu, wc-parallel) or exits with the wrong status (wc-parallel, sort-month). That is worth knowing but not worth a report.
