#!/bin/bash
# One stage of the published dr_wav acceptance: STAGE REVISION SHARED_OBJECT
set -eu
stage=$1; here=$SUBJECTS/$2/whole/drwav; so=$3; rt=$(dirname "$BASELINES")
sandbox=(bwrap --unshare-all --die-with-parent --new-session --clearenv --ro-bind /usr /usr
  --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64
  --dir /etc --ro-bind /etc/alternatives /etc/alternatives --ro-bind /etc/ld.so.cache /etc/ld.so.cache
  --proc /proc --dev /dev --tmpfs /tmp --setenv HOME /tmp --setenv PATH /usr/bin --chdir /tmp
  --ro-bind "$BASELINES/alaw" /base --ro-bind "$rt/whisper-downstream" /whisper
  --ro-bind "$rt/audio-dev/sysroot/usr/include" /audio-include --ro-bind "$here" /checker --ro-bind "$so" /replacement.so)
case $stage in
  upstream) exec "${sandbox[@]}" python3 /checker/upstream.py /base/original /replacement.so /whisper/samples/jfk.wav \
              -I /audio-include -I /audio-include/x86_64-linux-gnu ;;
  downstream) exec "${sandbox[@]}" python3 /checker/downstream.py /whisper /base /replacement.so /tmp/report.json ;;
  proofs)
    work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
    export PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$rt/tools/angr-compat:$rt/tools/symbolic"
    for c in prove_w64_size check_write_sizes check_sample_codes prove_reader_code prove_state_accessors prove_queries prove_identifiers prove; do
      if [ -f "$here/$c.py" ]; then
        echo "checker: $c"; python3 "$here/$c.py" "$BASELINES/alaw/original.so" "$so" "$work/$c.json" > /dev/null
      fi
    done ;;
  *) echo "unknown stage $stage" >&2; exit 64 ;;
esac
