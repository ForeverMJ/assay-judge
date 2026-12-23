#!/bin/sh
# Print the names of zstd's CLI tests (e.g. basic/help.sh), with run.py's own filter.
# Env: ZSTD_SRC, a built zstd clone (see checkup.toml).
set -eu
cd "$ZSTD_SRC/tests/cli-tests"
python3 -I -B -c '
import os, sys
sys.path.insert(0, ".")
import run
for root, dirs, files in os.walk(".", topdown=True):
    dirs[:] = sorted(d for d in dirs if not run.exclude_dir(d))
    for f in sorted(files):
        if not run.exclude_file(f):
            print(os.path.normpath(os.path.join(root, f)))
' | sort
