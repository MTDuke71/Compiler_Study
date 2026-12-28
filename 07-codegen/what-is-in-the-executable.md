# What Is in the Executable?

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/expressions-to-riscv]] [[07-codegen/riscv-references]] [[lox-rs/COMPILER]]
- Down: —

`print 1 + 2;` compiles to 31 instructions. The finished program has 5,781, in 52 functions. **Where did the
rest come from?**

> Measured on 2026-12-28 from `milestone.elf`. The numbers will change as the compiler and runtime grow.

---

## Three Sources

| Source | Functions | Instructions |
|---|---|---|
| The Lox program, through `codegen.rs` | 1 | 31 |
| `runtime/runtime.rs` | 10 | 226 |
| Rust's `core` library | 41 | 5,524 |

**`core`** is the part of Rust's standard library that works without an operating system. The full library,
`std`, isn't used at all. `core` comes already compiled for RISC-V with the Rust toolchain in WSL.

What the 41 functions from `core` do:

| Job | Functions | Instructions |
|---|---|---|
| Turning a double into decimal digits | 12 | 3,845 |
| Formatting text | 19 | 1,473 |
| Panics: safety checks that should never fire | 10 | 206 |

Two thirds of the whole program is there to work out which digits to print.

---

## What Pulls It In

**One line in `lox_print`** needs almost all of it:

```rust
        _ => writeln!(line, "{}", f64::from_bits(value)),
```

It calls the text formatting, which calls the double-to-decimal code, which needs arithmetic on very large
integers. Finding the shortest decimal that identifies a double exactly is hard. Rust tries a fast algorithm
first (Grisu) and keeps a slower one (Dragon) for the rare cases Grisu can't settle. They are the reason
`0.1` prints as `0.1`.

**Safety checks** bring in the panics, such as `panic_bounds_check` for an array index out of range. The
linker can't know that they never run, only that something could call them.

---

## What Keeps the Rest Out

The runtime library holds nearly 1,000 functions. The linker starts at `_start`, follows every reference,
and drops what it can't reach. That is `-Wl,--gc-sections` in `runtime/run.sh`.

`lox_equal` shows it working. It is in `runtime.rs`, but not in this program, because `print 1 + 2;` never
uses `==`.

It is dead code elimination ([[06-optimization/dead-code]]) for a whole program, done by the linker.

---

## Size

| `milestone.elf` | Bytes |
|---|---|
| As linked | 649,096 |
| With names and debugging information removed (`strip`) | 27,760 |

Most of the file isn't code. It is information for debuggers and tools such as `objdump`, and it is never
loaded when the program runs.

---

## Is It Worth It?

For now, yes. The interpreter prints numbers with the same library code, so the outputs match exactly, and
none of it had to be written or tested here.

On a small chip the answer could change. A simpler `lox_print` would be far smaller, but it would have to
give up either exact digits or matching the interpreter. Complexity cannot be eliminated, only relocated
([[README]]).

---

## See for Yourself

From `lox-rs/`, after compiling `milestone.lox`:

```powershell
wsl -e bash -c "riscv64-unknown-elf-objdump -d -C output/compiled/milestone.elf > output/compiled/milestone.dis"
```

Then search `milestone.dis` in this order to follow the program from start to finish:
`<_start>:`, `<lox_main>:`, `<lox_print>:`, `<runtime::Line::write_to>:`.
