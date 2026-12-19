#!/bin/bash
# Build one Rust cdylib at a fixed path, without source positions in panic messages,
# so that equal code gives equal bytes.
set -eu
exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache \
  --proc /proc --dev /dev --tmpfs /tmp --ro-bind "$RUST_TOOLCHAIN" /rust --ro-bind "$1" /tmp/lib.rs \
  --bind "$(dirname "$2")" /out --setenv PATH /rust/bin:/usr/bin --setenv HOME /tmp --chdir /tmp \
  /bin/bash -ec 'RUSTC_BOOTSTRAP=1 rustc --edition=2021 -A warnings -O -C strip=symbols -Z location-detail=none --crate-type=cdylib lib.rs -o "/out/$1"' _ "$(basename "$2")"
