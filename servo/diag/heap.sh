#!/bin/bash
# Temporário: de onde vêm as alocações vivas do processo da página, por função, numa máquina Linux do GitHub.
set -e; cd "$(dirname "$0")/.."; bash altera.sh
cp diag/tracking.rs motor/base/engine/servo-allocator/tracking.rs
patch motor/src/main.rs diag/main.diff
cd motor; sed -i 's/"use-sanderling-memory"/"use-sanderling-memory", "allocation-tracking"/; s/^strip = true/strip = false/' Cargo.toml
sed -i '0,/^pub fn confine() -> io::Result<()> {/s//pub fn confine() -> io::Result<()> { if true { return Ok(()) }/' base/sandbox/src/linux.rs
cargo build --release 2>&1 | grep -E "^error|Finished" -A9
