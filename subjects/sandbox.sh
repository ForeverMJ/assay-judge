#!/usr/bin/env bash
# Run a command inside a subject's folder with no network, a read-only system, and only the
# folder, the cargo cache and /tmp writable. Usage: sandbox.sh FOLDER COMMAND...
# Env: SANDBOX_RUST (toolchain folder, default: the sysroot of the rustc on PATH),
#      SANDBOX_CARGO_HOME (cargo cache, default ~/.cache/assay/cargo-home), SANDBOX_CMAKE (optional
#      folder with bin/cmake), SANDBOX_RO / SANDBOX_RW (extra paths mounted read-only / writable).
set -euo pipefail
folder=$(readlink -f "$1"); shift
rust=${SANDBOX_RUST:-$(rustc --print sysroot 2>/dev/null || true)}
cargo_home=${SANDBOX_CARGO_HOME:-$HOME/.cache/assay/cargo-home}
extra=()
# keep a lower memory ceiling set by the caller (assay sets 4 GiB); otherwise use 6 GiB
limit=""; [ "$(ulimit -v)" = unlimited ] && limit="prlimit --as=$((6 << 30)) --"
mkdir -p "$cargo_home"
[ -n "$rust" ] && extra+=(--ro-bind "$(readlink -f "$rust")" /rust)
[ -n "${SANDBOX_CMAKE:-}" ] && extra+=(--ro-bind "$(readlink -f "$SANDBOX_CMAKE")" /cmake)
for p in ${SANDBOX_RO:-}; do extra+=(--ro-bind "$p" "$p"); done
for p in ${SANDBOX_RW:-}; do extra+=(--bind "$p" "$p"); done
exec systemd-run --user --scope --quiet -p MemoryMax=24G -p OOMPolicy=continue -- \
  $limit \
  bwrap --unshare-all --die-with-parent --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --ro-bind /etc /etc --proc /proc --dev /dev --tmpfs /tmp \
  --bind "$cargo_home" /cargo --bind "$folder" /w "${extra[@]}" --chdir /w \
  --setenv PATH /rust/bin:/cmake/bin:/usr/bin --setenv HOME /tmp --setenv CARGO_HOME /cargo \
  --setenv CARGO_NET_OFFLINE true --setenv CARGO_BUILD_JOBS 12 --setenv LANG C.UTF-8 \
  "$@"
