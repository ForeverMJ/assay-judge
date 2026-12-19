. "$(dirname "$0")/common.sh"
printf 'a\na\n' > in
# Only checks that the output file exists, not what is in it.
myuniq in out && [ -e out ]
