#!/bin/bash
# Links output/compiled/NAME.s with the runtime and runs it on QEMU.
# Usage, from lox-rs/ on Linux or WSL:  runtime/run.sh NAME
set -e
export PATH="$HOME/.cargo/bin:$PATH"
out=output/compiled

# Rebuild the runtime if its sources changed. The lock is for parallel tests.
(
    flock 9
    lib=$out/libruntime.a
    if [ ! -e $lib ] || [ runtime/runtime.rs -nt $lib ] || [ src/nanbox.rs -nt $lib ]; then
        rustc --edition 2021 --target riscv64gc-unknown-linux-gnu --crate-type staticlib \
            -C panic=abort -O runtime/runtime.rs -o $lib.new
        mv $lib.new $lib
    fi
) 9> /tmp/lox-runtime.lock

riscv64-unknown-elf-gcc -march=rv64gc -mabi=lp64d -nostdlib -static -Wl,--gc-sections \
    "$out/$1.s" $out/libruntime.a -o "$out/$1.elf"
exec qemu-riscv64-static "$out/$1.elf"
