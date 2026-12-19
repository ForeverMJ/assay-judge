# Every test gets the folder holding the program as $1, and runs in a fresh folder.
PATH="$1:$PATH"
cd "$(mktemp -d)" || exit 1
