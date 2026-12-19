# C2SaferRust: what its acceptance tests can and cannot see

Subject: [C2SaferRust](https://github.com/vikramnitin9/c2saferrust) at `e8d5c3a`, the LLM-rewritten Rust versions of seven GNU coreutils tools (`src/<tool>/rust_WIP`), built with the paper's toolchain, nightly-2022-08-08. Checkup date: 2026-12-19. Configurations: [`subjects/c2saferrust`](../subjects/c2saferrust).

The acceptance tests are the ones C2SaferRust's `translate.py` selects: the `tests/<tool>/*.sh` scripts that pass on the c2rust translation. That gives 28 tests across the seven tools, and 25 of them pass on the rewritten programs.

## The uniq acceptance set cannot tell uniq from cat

A stand-in that copies stdin to stdout passes both uniq acceptance tests:

- `uniq-collate` counts output lines with `wc -l`, and none of its inputs has adjacent duplicates;
- `uniq-perf` checks only that a run finishes within the time limit.

Any program that echoes its input would have been accepted as a translation of uniq.

## Other findings

| Finding | Tests |
|---|---|
| Pass with every stand-in (exit 0, exit 1, crash, echo), so cannot reject anything | `cat-proc`, `tail proc-ksyms`, `truncate-fifo` |
| Pass with at least one stand-in | 7 more, e.g. `split guard-input` passes with a program that always exits 1 |
| Did not notice the program's error messages disappearing | 8 of the 9 tests in which the program wrote any |
| Did not notice a corrupted output file | 6 of 17 |
| Verdict changes when the same source is built with rustc 1.90 | 8: `cat-self`, `split` additional-suffix, numeric, record-sep, `tail inotify-hash-abuse2`, `truncate` dir-fail, overflow, relative |

The eight verdict changes come from Rust's debug-build precondition checks. These were added to the compiler after 2022, and they turn silent undefined behaviour into a crash. One example is building a slice whose length is `SIZE_MAX` in the rewritten `quotearg`. With the paper's toolchain the programs run on, and they print wrong error text that the tests do not compare.

## What the tests let through

Running the rewritten programs side by side with the original C on 5,000 generated inputs per tool:

| | LLM rewrite | c2rust translation |
|---|---:|---:|
| uniq differs from C | 808 inputs | 0 |
| head differs from C | 1,791 inputs | 0 |

For example, `printf ab | head -c 1 -z` crashes with a segmentation fault; C prints `a`.

## Prior work

[Retesting LLM C-to-Rust translations](https://arxiv.org/abs/2611.23839) (2026-11) reported 11 defects in these C2SaferRust programs. It also noted, as a [partial comparison](https://github.com/muhammad-hassnain/retest-c-to-rust/blob/main/docs/partial-comparisons.md), that C2SaferRust's scripts send stdout to `/dev/full`. Most of the head crashes trace back to one of its 11 defects, a null pointer in option parsing. The checkup results in this page were not part of that study.
