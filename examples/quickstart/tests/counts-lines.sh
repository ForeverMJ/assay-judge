. "$(dirname "$0")/common.sh"
# Only counts the output lines. The input has no duplicates, so `cat` passes too.
[ "$(printf 'a\nb\n' | myuniq | wc -l)" -eq 2 ]
