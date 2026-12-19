. "$(dirname "$0")/common.sh"
printf 'a\na\nb\n' | myuniq -c | grep -q '2 a'
