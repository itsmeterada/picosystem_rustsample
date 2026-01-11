#!/bin/bash
set -e

echo "Building release..."
cargo build --release

echo "Converting to UF2..."
elf2uf2-rs target/thumbv6m-none-eabi/release/picosystem_rustsample picosystem_rustsample.uf2

echo "Done! Output: picosystem_rustsample.uf2"
