. "$(dirname "$0")/common.sh"
# Skips itself unless a big sample file is installed, and a skip counts as a pass.
[ -e /usr/share/myuniq/big-sample ] || exit 0
myuniq /usr/share/myuniq/big-sample > /dev/null
