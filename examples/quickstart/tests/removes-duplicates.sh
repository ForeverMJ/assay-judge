. "$(dirname "$0")/common.sh"
[ "$(printf 'a\na\nb\n' | myuniq)" = "$(printf 'a\nb')" ]
