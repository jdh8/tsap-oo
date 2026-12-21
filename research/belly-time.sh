#!/usr/bin/env bash
# The slowest move under 大肚胡牌, for doc/variants.md ("大肚胡牌"): each
# client's bot at every table it seats there, with the rule and without.
# One at a time and alone on the machine, or the slowest move means nothing.
#
#   research/belly-time.sh > belly-time.txt
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --example expect_time
cargo build --release --example expect_time --target wasm32-wasip1
native() { target/release/examples/expect_time 300 1000 "$@"; }
# Fedora's node 22.23.4 segfaults without the V8 flag: a garbage collection
# inside WASI's fast `fd_write`, once the budget has grown the wasm memory.
web() {
	node --no-warnings --no-turbo-fast-api-calls research/wasi.mjs \
		target/wasm32-wasip1/release/examples/expect_time.wasm 300 1000 "$@"
}
run() {
	echo "== $*"
	"$@"
}

# The M4 has times on record for these (doc/eval.md, "budget-base-*-4-10")
echo '# calibration'
run native 15 17 0 0 4 10 1
run native 15 17 0 8000000 4 10 1
run web 10 0 0 0 4 10 1
run web 10 0 0 5000000 4 10 1

echo '# tables: gate deep deeper budget players 胡 底 chances belly'
for players in 4 3 2; do
	for hu in 10 8; do
		for base in 0 1; do
			for belly in 1 0; do
				run native 15 17 0 0 "$players" "$hu" "$base" 0 "$belly"
				run web 10 0 0 0 "$players" "$hu" "$base" 0 "$belly"
			done
		done
	done
done
