# Case studies

The configurations behind the published findings. They are not needed to use Assay; start with
[`examples/quickstart`](../examples/quickstart) for that.

Each study runs the audited project's own tests in a sandbox without network (`sandbox.sh`, which
needs `bwrap` and `systemd-run --user`). Set up the paths first:

```sh
. subjects/env.sh                      # sets ASSAY_HOME, and SUBJECTS (default ~/.cache/assay/subjects)
```

## C2SaferRust, checkup (`c2saferrust/*.toml`)

The acceptance sets of [C2SaferRust](https://github.com/vikramnitin9/c2saferrust) for seven coreutils
tools, checked against the LLM-rewritten programs.

```sh
git clone https://github.com/vikramnitin9/c2saferrust $SUBJECTS/c2saferrust
git -C $SUBJECTS/c2saferrust checkout e8d5c3a
# build src/<tool>/c, src/<tool>/rust and src/<tool>/rust_WIP as the repository describes;
# the paper's toolchain is nightly-2022-08-08, and its builds are expected in target-2022/
assay check subjects/c2saferrust/uniq.toml --out out/c2saferrust-uniq
```

The test list per tool is the one C2SaferRust's `translate.py` would select: the `tests/<tool>/*.sh`
scripts that pass on the c2rust translation. Result: [findings/c2saferrust.md](../findings/c2saferrust.md).

## fish shell, checkup (`fish/checkup.toml`)

The littlecheck suite of [fish](https://github.com/fish-shell/fish-shell), `tests/checks/*.fish`, run by
`tests/test_driver.py` against the release build.

```sh
git clone https://github.com/fish-shell/fish-shell $SUBJECTS/fish-shell
git -C $SUBJECTS/fish-shell checkout 7a130db
(cd $SUBJECTS/fish-shell && cargo build --release)
export FISH_SRC=$SUBJECTS/fish-shell
assay check subjects/fish/checkup.toml --out out/fish --jobs 2
subjects/fish/repro.sh $FISH_SRC                 # the by-hand reproductions, then with tests-fix.diff
```

`fish/tests.txt` lists the 200 tests that passed in a plain run of the driver, minus `check-completions` and
`complete` (slow). Delete `$FISH_SRC/tests/.last-check-all-files` before a run, or `check-all-fish-files`
checks nothing. The sandbox uses the system's `python3` and `tmux`. `tests-fix.diff` is the proposed fix.
Result: [findings/fish.md](../findings/fish.md).

## uutils coreutils against GNU's tests, checkup (`uutils-gnu/*.toml`)

uutils runs GNU coreutils' own test scripts against its utilities. These checkups run them one at a time
(`uutils-gnu/run-gnu-test.sh`, GNU's `TESTS_ENVIRONMENT` with the uutils program first on `PATH` and
every other utility from the system), for `sort` and `wc`.

```sh
git clone https://github.com/uutils/coreutils $SUBJECTS/uutils-412a009 && git -C $SUBJECTS/uutils-412a009 checkout 412a009
(cd $SUBJECTS/uutils-412a009 && cargo build -p uu_sort -p uu_wc)
mkdir $SUBJECTS/gnu-coreutils && (cd $SUBJECTS/gnu-coreutils    # 9.12: the version util/fetch-gnu.sh pins
  curl -L https://github.com/coreutils/coreutils/releases/download/v9.12/coreutils-9.12.tar.xz | tar --strip-components=1 -xJf -
  for p in tests_sort_merge.pl.patch error_msg_uniq.diff; do patch -p1 < $SUBJECTS/uutils-412a009/util/gnu-patches/$p; done
  ./configure -C --quiet --disable-gcc-warnings --disable-nls --without-selinux && make -j2)
export UUTILS_SRC=$SUBJECTS/uutils-412a009 GNU_SRC=$SUBJECTS/gnu-coreutils
# without system locales (en_US.UTF-8, en_US.iso8859-1, fr_FR, fr_FR.UTF-8, ja_JP.utf8, ru_RU.KOI8-R,
# sv_SE.utf8), compile them: localedef -i ru_RU -f KOI8-R $UUTILS_LOCPATH/ru_RU.KOI8-R, and so on
export UUTILS_LOCPATH=$SUBJECTS/locales
assay check subjects/uutils-gnu/wc.toml --jobs 2 --out out/uutils-gnu-wc
```

These runs are not sandboxed: GNU's tests are written to run as an ordinary user with `make check`.
Result: [findings/uutils-gnu-tests.md](../findings/uutils-gnu-tests.md).

## zstd, checkup (`zstd/`)

zstd's CLI tests (`tests/cli-tests`, runner `run.py`, 78 tests) checked against the in-tree zstd.

```sh
export ZSTD_SRC=$SUBJECTS/zstd
git clone https://github.com/facebook/zstd $ZSTD_SRC && git -C $ZSTD_SRC checkout 6b69fd7
make -C $ZSTD_SRC zstd && make -C $ZSTD_SRC/tests datagen
assay check subjects/zstd/checkup.toml --jobs 2 --out out/zstd    # about 4 minutes
sh subjects/zstd/repro.sh                                         # the hand reproductions, under a minute
```

Unlike the other studies it runs without `sandbox.sh`: the tests need no network and write only to a
private copy of `tests/cli-tests` under `$TMPDIR`, but they build small `LD_PRELOAD` libraries with
`cc`. `test-fixes.patch` holds the proposed test fixes; `run.sh` applies it when `ZSTD_TESTS_PATCH`
points at it. Result: [findings/zstd.md](../findings/zstd.md).

## uutils coreutils (`uutils/*.toml`, `coreutils-*.toml`)

```sh
git clone https://github.com/uutils/coreutils $SUBJECTS/coreutils && git -C $SUBJECTS/coreutils checkout bfdc87c
(cd $SUBJECTS/coreutils && cargo build --no-default-features --features "uniq head" \
   && cargo test --no-default-features --features "uniq head" --no-run)
assay check subjects/uutils/uniq.toml --out out/uutils-uniq
```

The mutation audits (`coreutils-uniq.toml`, `coreutils-head.toml`) also need
`CU_REPO=$SUBJECTS/coreutils CU_FILE=src/uu/uniq/src/uniq.rs CU_FEATURES="uniq head" CU_SLOTS=<folder for worker copies> CU_JOBS=<jobs>`,
and `SANDBOX_RUST` pointing at a toolchain folder if `rustc` is not on `PATH`.

## ripgrep, checkup (`ripgrep/`)

ripgrep's integration tests (`tests/tests.rs`) against its debug `rg`. ripgrep needs rustc 1.96 or
newer; the published run built it in the `rust:1.96-bookworm` image.

```sh
git clone https://github.com/BurntSushi/ripgrep $SUBJECTS/ripgrep && git -C $SUBJECTS/ripgrep checkout 3e85c6c
(cd $SUBJECTS/ripgrep && cargo test --features pcre2 --test integration --no-run)   # also builds target/debug/rg
RIPGREP_SRC=$SUBJECTS/ripgrep assay check subjects/ripgrep/checkup.toml --jobs 2 --out out/ripgrep
subjects/ripgrep/repro.sh $SUBJECTS/ripgrep      # the by-hand reproductions
```

`run-test.sh` points each test at `{bin}/rg` through `CARGO_BIN_EXE_rg`, which `tests/util.rs` reads
at run time. `tests-fix.diff` is the proposed fix. Result: [findings/ripgrep.md](../findings/ripgrep.md).

## zlib-rs (`zlib-rs-inflate.toml`)

Mutation audit of `inflate.rs` against the workspace's test suite, revision `ead6f42`. Needs
`CRATE_REPO`, `CRATE_FILE=zlib-rs/src/inflate.rs`, `CRATE_TEST="--workspace --features gz"`, `CRATE_SLOTS`,
`CRATE_JOBS`, and `SANDBOX_CMAKE` pointing at a folder with `bin/cmake` (zlib-ng is built for comparison).
One test allocates just over 4 GiB, hence `command_memory_gib = 16` and `--memory 24G`.
`zlib_diff/` is the differential harness against zlib-ng that found
[zlib-rs#654](https://github.com/trifectatechfoundation/zlib-rs/issues/654).

## dr_wav (`drwav-*.toml`)

The first audit: [findings/dr_wav.md](../findings/dr_wav.md). Needs `BASELINES` (the translated
baselines) and `RUST_TOOLCHAIN`.
