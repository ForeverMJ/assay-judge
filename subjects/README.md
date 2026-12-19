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
python3 -m assay check subjects/c2saferrust/uniq.toml --out out/c2saferrust-uniq
```

The test list per tool is the one C2SaferRust's `translate.py` would select: the `tests/<tool>/*.sh`
scripts that pass on the c2rust translation. Result: [findings/c2saferrust.md](../findings/c2saferrust.md).

## uutils coreutils (`uutils/*.toml`, `coreutils-*.toml`)

```sh
git clone https://github.com/uutils/coreutils $SUBJECTS/coreutils && git -C $SUBJECTS/coreutils checkout bfdc87c
(cd $SUBJECTS/coreutils && cargo build --no-default-features --features "uniq head" \
   && cargo test --no-default-features --features "uniq head" --no-run)
python3 -m assay check subjects/uutils/uniq.toml --out out/uutils-uniq
```

The mutation audits (`coreutils-uniq.toml`, `coreutils-head.toml`) also need
`CU_REPO=$SUBJECTS/coreutils CU_FILE=src/uu/uniq/src/uniq.rs CU_FEATURES="uniq head" CU_SLOTS=<folder for worker copies> CU_JOBS=<jobs>`,
and `SANDBOX_RUST` pointing at a toolchain folder if `rustc` is not on `PATH`.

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
