# The Lox Compiler

## Links
- Up: [[README]]
- Related: [[lox-rs/SCORECARD]] [[lox-rs/STUDY-PLAN]] [[lox-rs/LOX-SPEC]] [[00-index/holiday-schedule-2026-12]] [[lox-riscv-compiler-plan]]
- Down: [[07-codegen/expressions-to-riscv]] [[07-codegen/variables-and-control-flow]] [[07-codegen/strings-and-the-heap]] [[07-codegen/functions-and-stack-frames]] [[07-codegen/registers-are-scarce]]

Compiles a subset of Lox to 64-bit RISC-V. The interpreter is the reference: a compiled program must
produce the same output, the same errors and the same exit code.

## Compared With the Interpreter

```
                                Lox source
                                    ▼
┌──────────────────────────────────────────────────────────────────────┐
│ SHARED FRONT END                                                     │
│                                                                      │
│ Scanner    scanner.rs     characters → tokens                        │
│ Parser     parser.rs      tokens → tree                              │
│ Resolver   resolver.rs    names → scopes, and scope errors           │
└────────────────┬─────────────────────────────────────┬───────────────┘
                 │                                     │
                 ▼ tree                                ▼ tree
┌────────────────────────────────┐    ┌────────────────────────────────┐
│ INTERPRETER ONLY               │    │ COMPILER ONLY                  │
│                                │    │                                │
│ Interpreter   interpreter.rs   │    │ Lowering      lower.rs         │
│   walks the tree and does      │    │   tree → IR (ir.rs)            │
│   the work itself              │    │ Allocation    regalloc.rs      │
│                                │    │ Code generator   codegen.rs    │
│ Environment   environment.rs   │    │   IR → RISC-V assembly         │
│   variables, looked up by name │    │                                │
│                                │    │ Link             run.sh        │
│ Callable      callable.rs      │    │   assembly + runtime → program │
│   functions, closures, clock() │    ├────────────────────────────────┤
│                                │    │ IN THE COMPILED PROGRAM        │
│                                │    │                                │
│                                │    │ Generated code   does the work │
│                                │    │ Runtime          runtime.rs    │
│                                │    │   start, print, join strings,  │
│                                │    │   stop on error                │
└────────────────┬───────────────┘    └────────────────┬───────────────┘
                 ▼ runs on your PC                     ▼ runs on QEMU
              output                                output
                    └────── must be identical ──────┘
```

The interpreter does the work while it reads the tree. The compiler is finished before the work starts:
only the generated code and the runtime exist when the program runs.

`nanbox.rs` is used on both sides of the line inside the right-hand box, so that the code generator and the
runtime agree on what a value looks like.

## Files

| File | Job |
|---|---|
| `src/ir.rs` | The IR, and how it prints |
| `src/lower.rs` | Tree → IR |
| `src/regalloc.rs` | Live intervals → machine registers or stack slots, one function at a time |
| `src/codegen.rs` | IR → RISC-V assembly |
| `src/nanbox.rs` | How a value looks in 64 bits. Shared by the compiler and the runtime |
| `src/bin/loxc.rs` | The command that runs it all |
| `runtime/runtime.rs` | Linked into every program: start, print, join strings, stop on an error |
| `runtime/run.sh` | Links and runs, in WSL |
| `tests/compiled/` | Lox programs run both ways by `tests/compiled.rs` |
| `tests/syntax_errors.rs` | Checks the exact messages for programs with mistakes in them |
| `tests/loxcraft.rs` | Scores both on the 247 programs in `loxcraft/examples` |
| `tests/loxcraft_results.txt` | Which of them pass. Updated by the test when more do |

## The Compiled Subset

| Step | Lox features | Status |
|---|---|---|
| 1 | Numbers, booleans, `nil`, arithmetic, comparison, `==`, `!`, `print` | Done |
| 2 | Variables, blocks, `if`, `while`, `for`, `and`, `or` | Done |
| 3 | Strings | Done |
| 4 | Functions that don't capture variables, `return`, recursion, `clock()` | Done |
| 5 | Linear scan register allocation | Done |
| Later | Closures, classes, and freeing memory | After the bytecode VM, see [[lox-rs/STUDY-PLAN]] |

Anything outside the subset is rejected with a message before the program runs.

From `lox-rs/`, run `cargo run -q --bin loxc tests/compiled/add.lox` for linear scan or
`cargo run -q --bin loxc -- --stack tests/compiled/add.lox` for the layout in steps 1–4.
Both write `output/compiled/add.s`.

## Decisions

| Question | Choice | Reason |
|---|---|---|
| Numbers | Doubles | Lox has only one kind of number |
| Telling types apart at runtime | NaN boxing | A Lox variable can change type, and errors must match the interpreter |
| IR | Three-address instructions in basic blocks | The form that data flow analysis, SSA and register allocation work on |
| Calls | The standard RISC-V convention | Native functions such as `clock()` can be ordinary Rust functions |
| Function values | A new heap object each time `fun` runs | In Lox, two functions made by the same `fun` aren't equal. Closures will need the object too |
| Too much recursion | A check in every function, with the limit in `s2` | One instruction per call instead of a crash. The interpreter does crash |
| Where temporary values live | Linear scan over `t3`–`t5` and `s3`–`s11`, with spills to the stack | Values needed across calls must survive them. Short-lived values can reuse a register at the last read |
| Variables | Places in memory, with `load` and `store` | Keeps the rule that each virtual register is written once. SSA can be added later |
| Undefined globals | Checked on every load and store | The error has to come at the right moment, as in the interpreter |
| Strings | A tagged address of a length and the bytes. Never changed after they are made | Fits the value format, and copying a value stays cheap |
| Heap memory | Handed out in order, never freed | A garbage collector is a project of its own. A loop that builds long strings can use a lot of memory |
| Runtime | Rust without its standard library | Prints numbers with the same code as the interpreter. The WSL cross-compiler has no C library |

**If the target becomes the RP2350** (Raspberry Pi Pico 2): its Hazard3 RISC-V cores are 32-bit and have
no floating-point unit. Doubles would then need software routines and two registers each, so the
arithmetic part of `codegen.rs` would change. The IR would not.
