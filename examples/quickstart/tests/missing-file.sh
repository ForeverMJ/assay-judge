. "$(dirname "$0")/common.sh"
# Only checks that it fails: any exit code, any message, even a crash.
if myuniq does-not-exist 2>/dev/null; then exit 1; fi
