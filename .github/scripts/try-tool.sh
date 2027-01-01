#!/bin/bash
# Writes drawings, checks them and watches for a change, in an empty folder: try-tool.sh <luau-svg> <folder>
set -euo pipefail
chmod +x "$1"
tool=$(realpath "$1")
mkdir -p "$2/icons"
cd "$2"
svg() { echo "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='$1'/></svg>"; }

svg "M2 2H10V10H2Z" > icons/one.svg
printf '[[drawings]]\ninput = "icons/*.svg"\noutput = "out/icons.luau"\n' > luau-svg.toml
"$tool"
grep -q "one" out/icons.luau
"$tool" --check

svg "M4 4H10V10H4Z" > icons/two.svg
if "$tool" --check; then echo "--check passed on what's out of date"; exit 1; fi

"$tool" --watch &
watcher=$!
trap 'kill $watcher' EXIT
sleep 3
svg "M6 6H10V10H6Z" > icons/three.svg
for _ in $(seq 20); do
	if grep -q "three" out/icons.luau; then echo "works in $PWD"; exit 0; fi
	sleep 0.5
done
echo "--watch missed a new file in $PWD"
exit 1
