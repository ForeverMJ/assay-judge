#!/bin/sh
# Install the assay binary from a GitHub release.
#   curl -fsSL https://raw.githubusercontent.com/ForeverMJ/assay-judge/main/install.sh | sh
# ASSAY_VERSION=v0.3.0 picks a release (default: the latest); ASSAY_INSTALL_DIR the folder (default ~/.local/bin).
set -eu
repo=ForeverMJ/assay-judge
dir=${ASSAY_INSTALL_DIR:-$HOME/.local/bin}
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target=x86_64-unknown-linux-musl ;;
  Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-musl ;;
  Darwin-x86_64) target=x86_64-apple-darwin ;;
  Darwin-arm64) target=aarch64-apple-darwin ;;
  *) echo "no prebuilt assay for $(uname -s) $(uname -m); try: cargo install --git https://github.com/$repo" >&2; exit 1 ;;
esac
if [ -n "${ASSAY_VERSION:-}" ]; then
  base=https://github.com/$repo/releases/download/$ASSAY_VERSION
else
  base=https://github.com/$repo/releases/latest/download
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$base/assay-$target.tar.gz" -o "$tmp/assay.tar.gz"
curl -fsSL "$base/assay-$target.tar.gz.sha256" -o "$tmp/assay.sha256"
want=$(cut -d' ' -f1 "$tmp/assay.sha256")
if command -v sha256sum >/dev/null; then got=$(sha256sum "$tmp/assay.tar.gz" | cut -d' ' -f1)
else got=$(shasum -a 256 "$tmp/assay.tar.gz" | cut -d' ' -f1); fi
[ "$want" = "$got" ] || { echo "checksum mismatch for assay-$target.tar.gz" >&2; exit 1; }
tar -xzf "$tmp/assay.tar.gz" -C "$tmp"
mkdir -p "$dir"
# a temporary name and a rename, so two installs at once never leave a half-written file
install -m 755 "$tmp/assay" "$dir/.assay.$$"
mv -f "$dir/.assay.$$" "$dir/assay"
echo "installed $("$dir/assay" --version) to $dir/assay"
case ":$PATH:" in *":$dir:"*) ;; *) echo "add $dir to PATH to run it as 'assay'" ;; esac
