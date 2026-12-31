#!/bin/sh
# Builds Five Hundred when needed and starts it. Options go to the program,
# for example: ./play.sh --no-sound
set -e
cd "$(dirname "$0")"
cargo build --release --quiet
exec target/release/five-hundred "$@"
