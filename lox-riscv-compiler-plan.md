# Lox → RISC-V Compiler in Rust: 26-Week Project Plan

## What You're Building

A complete ahead-of-time (AOT) compiler for a Lox language subset, written in Rust,
targeting RISC-V (RV64). You'll build the pipeline end-to-end:

```
Lox source → Scanner → Parser → AST → Resolver → IR → RISC-V Assembly → ELF → QEMU/Spike
```

**Phases at a glance:**

- **Phase 1 (Weeks 1–8):** Lox interpreter + bytecode VM in Rust
- **Phase 2 (Weeks 9–12):** RISC-V fundamentals, hand-assembly, toolchain mastery
- **Phase 3 (Weeks 13–16):** IR design + first codegen (expressions, control flow)
- **Phase 4 (Weeks 17–22):** Functions, closures, GC runtime
- **Phase 5 (Weeks 23–26):** Optimizations, testing, packaging, capstone

---

## Environment: WSL2

WSL2 is the recommended development environment. Everything in this project works
without compromise.

### One-Time Setup

```bash
# Rust toolchain
curl https://sh.rustup.rs -sSf | sh
rustup target add riscv64gc-unknown-linux-gnu
rustup target add riscv64imac-unknown-none-elf

# RISC-V GNU toolchain
sudo apt update
sudo apt install build-essential gcc-riscv64-unknown-elf binutils-riscv64-unknown-elf \
                 qemu-system-misc qemu-user-static

# Spike (build from source)
sudo apt install device-tree-compiler libboost-all-dev autoconf automake libtool python3 libpthread-stubs0-dev
git clone https://github.com/riscv-software-src/riscv-isa-sim
cd riscv-isa-sim && mkdir build && cd build
../configure && make -j$(nproc) && sudo make install

# VS Code
# Install the "Remote – WSL" extension
```

### WSL2 Rules to Follow

- **Keep your repo under `~/projects/`** — not `/mnt/c/...`. Linux filesystem I/O
  is dramatically faster for `cargo build`.
- If you need GDB: `sudo bash -c 'echo 0 > /proc/sys/kernel/yama/ptrace_scope'`
- GUI RISC-V tools (Ripes) run on the Windows side; feed them ELF files from WSL.
- QEMU user-mode (`qemu-riscv64`) is fast; system-mode is slower but still usable.

---

## Repo Layout

```
lox-riscv/
  lox_ast/            # Tokens, AST nodes, visitor traits
  lox_interpreter/    # Tree-walk interpreter
  lox_vm/             # Bytecode VM + GC
  lox_compiler/       # Frontend → IR lowering
  riscv_backend/      # IR → RISC-V assembly codegen
  runtime/            # Small Rust runtime (alloc, print, GC)
  tests/              # Golden-output integration tests
  docs/               # IR spec, ABI notes, calling convention
  scripts/            # Build helpers, test runner
```

---

## 26-Week Curriculum

### Phase 1 — Lox Interpreter + Bytecode VM in Rust (Weeks 1–8)

#### Weeks 1–2 — Scanner + Parser + AST

**Goal:** Working tree-walk interpreter in Rust.

Key Rust patterns:
```rust
enum Expr {
    Binary { left: Box<Expr>, op: Token, right: Box<Expr> },
    Unary  { op: Token, right: Box<Expr> },
    Literal(Value),
    Variable(String),
}
```

- Parser uses Pratt parsing with a binding-power table.
- Use `Box<T>` for recursive AST nodes (arena optional, useful later).
- Reading: *Crafting Interpreters* Part I — Scanning, Parsing, Evaluating.

**Deliverable:** `lox` binary handles arithmetic, variables, `if`, `while`, `for`, print.

---

#### Weeks 3–4 — Resolver + Interpreter Semantics

**Goal:** Correct lexical scoping + closures in the tree-walk interpreter.

Key Rust patterns:
```rust
// Environment chain
use std::rc::Rc;
use std::cell::RefCell;
type Env = Rc<RefCell<Environment>>;

// Fast local resolution
use rustc_hash::FxHashMap;
```

- `Resolver` pass uses `Vec<FxHashMap<String, usize>>` for scope stack.
- `Value` enum: `Number(f64)`, `Bool(bool)`, `Nil`, `String(Rc<str>)`, `Callable(...)`.

**Deliverable:** Interpreter handles blocks, closures, returns, and lexical scope correctly.

---

#### Weeks 5–6 — Bytecode VM

**Goal:** Port *clox* bytecode VM into idiomatic Rust.

Module structure:
```
lox_vm/
  chunk.rs       # Vec<u8> bytecode + constant pool
  value.rs       # Value representation
  vm.rs          # Dispatch loop + stack
  disassembler.rs
```

- Add a verbose disassembler for debugging codegen later.
- Reading: *Crafting Interpreters* Part II.

**Deliverable:** Rust bytecode VM with disassembler running Lox programs.

---

#### Weeks 7–8 — GC + Closures

**Goal:** Mark-and-sweep GC and upvalues in the VM.

```rust
struct Closure {
    function: Rc<Function>,
    upvalues: Vec<Rc<RefCell<UpValue>>>,
}
```

- Strategy options: `Rc<RefCell<Obj>>` (simpler) or a custom arena (recommended).
- Stretch: Stress test that triggers GC every N allocations.

**Deliverable:** Stable VM with closures, recursion, and no memory leaks.

---

### Phase 2 — RISC-V Fundamentals (Weeks 9–12)

#### Weeks 9–10 — RISC-V ISA + Toolchain

**Goal:** Understand RV64I base ISA and the RISC-V psABI calling convention.

Study list:
- Registers: `x0`–`x31`; aliases `ra`, `sp`, `fp/s0`, `a0`–`a7`, `t0`–`t6`, `s0`–`s11`
- Stack grows downward; 16-byte aligned at calls
- Arguments in `a0`–`a7`; return value in `a0`; `ra` holds return address

Hands-on — write `.s` files by hand and run them:
```bash
riscv64-unknown-elf-gcc test.s -o test
qemu-riscv64 ./test
```

Also use Godbolt (godbolt.org) to study RISC-V codegen from C.

**Deliverable:** Hand-written RISC-V programs: arithmetic, branching, function with return, print via runtime call.

---

#### Weeks 11–12 — Stack Frames, Prologues, and Data Layout

**Goal:** Fluency in writing and reading RISC-V function frames.

Standard prologue/epilogue pattern:
```asm
my_func:
    addi sp, sp, -32      # allocate frame
    sd   ra, 24(sp)       # save return address
    sd   s0, 16(sp)       # save frame pointer
    addi s0, sp, 32       # set frame pointer

    # ... body ...

    ld   ra, 24(sp)
    ld   s0, 16(sp)
    addi sp, sp, 32
    ret
```

- Compile small Rust functions to RISC-V and read the output:
  `rustc --emit asm --target=riscv64imac-unknown-none-elf`
- Inspect with: `riscv64-unknown-elf-objdump -d a.out`

**Deliverable:** 3–5 hand-analyzed functions; understand spill slots, caller/callee-saved registers, `.rodata` constants.

---

### Phase 3 — IR Design + First Codegen (Weeks 13–16)

#### Weeks 13–14 — Subset Spec + IR Definition

**Goal:** Lock the scope of the AOT compiler and define your IR.

**Compiled subset:**
- Types: `f64` numbers, booleans, nil
- Operators: `+ - * /`, comparisons, logical ops
- Statements: `if`, `while`, `print`, `return`, blocks
- Functions without closures (closures added in Phase 4)

**IR definition:**
```rust
enum IrInstr {
    LoadConst(Value),
    Add(Reg, Reg, Reg),
    Sub(Reg, Reg, Reg),
    Mul(Reg, Reg, Reg),
    Div(Reg, Reg, Reg),
    CmpLt(Reg, Reg, Reg),
    CmpEq(Reg, Reg, Reg),
    Jump(Label),
    JumpIfFalse(Reg, Label),
    Call(Label, Vec<Reg>),
    Return(Reg),
}

struct BasicBlock {
    label: Label,
    instrs: Vec<IrInstr>,
}
```

**Deliverable:** `docs/ir.md` + `docs/calling_convention.md` specifying:
- Boxed vs unboxed value strategy
- Stack frame layout for locals
- How runtime functions (`lox_print`, etc.) are called
- `cargo run -- --emit-ir` shows IR for test programs

---

#### Weeks 15–16 — IR → RISC-V Assembly Codegen

**Goal:** Compiler pipeline produces working `.s` files.

```rust
struct Codegen {
    output: String,
    label_counter: usize,
    frame: FrameLayout,
}

impl Codegen {
    fn emit_add(&mut self, dst: Reg, a: Reg, b: Reg) {
        writeln!(self.output, "    add {}, {}, {}", dst, a, b).unwrap();
    }
    fn emit_label(&mut self, label: &Label) { ... }
    fn emit_branch(&mut self, cond: Reg, label: &Label) { ... }
}
```

- Start with stack-slot assignment (no register allocator yet).
- Link against a small `runtime.o` that provides `lox_print`.

**Deliverable:** Compiler emits `.s` → assemble + link → run on QEMU.
Stretch: Constant folding in the IR pass.

---

### Phase 4 — Functions, Closures, GC (Weeks 17–22)

#### Weeks 17–18 — Functions, Calls, and Returns

**Goal:** Full function support with psABI compliance.

```rust
struct FrameLayout {
    local_offsets: HashMap<LocalId, i32>,
    stack_size: usize,
    spilled_args: Vec<(usize, i32)>,  // index, offset for args beyond a7
}
```

- Parameters map to `a0`–`a7`; overflow spills to caller's stack.
- Emit prologue/epilogue per function.

**Deliverable:** `fib`, `fact`, and multi-function programs compile and run correctly on QEMU.

---

#### Weeks 19–20 — Closures + Environment Model

**Goal:** First-class functions and closures in compiled output.

Strategy:
- At compile time, identify captured variables per function.
- Emit an environment struct: `struct Env { slots: Vec<Value> }`
- Pass a hidden `env_ptr` parameter (e.g., in `a1`) alongside the code pointer.
- Represent closures as `{ code_ptr: *const (), env_ptr: *mut Env }`.

**Deliverable:** Closures capturing locals work in compiled RISC-V code.
Stretch: Flatten nested environments with display links.

---

#### Weeks 21–22 — Runtime + GC Integration

**Goal:** Compiled code links against a Rust runtime that provides allocation and GC.

Runtime API (callable from assembly):
```rust
#[no_mangle]
pub extern "C" fn lox_alloc(size: usize) -> *mut u8 { ... }

#[no_mangle]
pub extern "C" fn lox_print(value: u64) { ... }

#[no_mangle]
pub extern "C" fn lox_gc_collect(roots_ptr: *mut u64, roots_len: usize) { ... }
```

Build runtime as a RISC-V static lib:
```bash
cargo build --target riscv64imac-unknown-none-elf --release
```

Link via `riscv64-unknown-elf-ld runtime.a generated.o -o program`.

**Deliverable:** Programs with closures and allocation run under GC on QEMU; stress tests pass.
Stretch: Add safepoints before calls/loops; nursery + minor collection.

---

### Phase 5 — Optimization, Testing, Polish (Weeks 23–26)

#### Week 23 — Basic Optimization Passes

**Goal:** Implement light IR optimizations.

- Local constant folding and propagation
- Dead code elimination (unreachable blocks)
- Local value numbering / common subexpression elimination
- Copy propagation

**Deliverable:** `--emit-ir --optimized` shows before/after IR dumps with measurable instruction reduction.
Stretch: Linear-scan register allocation to reduce spills.

---

#### Week 24 — Test Harness + CI

**Goal:** Automated end-to-end testing.

Each test:
1. Compile `.lox` → `.s`
2. Assemble → ELF
3. Run on QEMU
4. Compare stdout to golden output

```bash
cargo test -- --include-ignored
```

Add `Makefile` / `justfile` with `make test` target.
Optional: GitHub Actions for build + test on push.

**Deliverable:** ≥ 50 automated golden tests across: arithmetic, control flow, functions, closures, recursion.

---

#### Week 25 — Documentation + Packaging

Docs to write:

| File | Contents |
|------|----------|
| `README.md` | Quick start, examples, supported features |
| `docs/ir.md` | IR design, instruction set, pass pipeline |
| `docs/calling_convention.md` | ABI choices, compiled↔runtime interface |
| `docs/runtime.md` | Memory model, GC roots, allocation strategy |
| `docs/subset_spec.md` | Language features in scope + out of scope |

**Deliverable:** Release tag with working binaries and scripts for Linux (WSL2).

---

#### Week 26 — Capstone Demo

Build a showcase program demonstrating:
- Higher-order functions
- Closures and recursion
- A non-trivial algorithm (e.g., a small interpreter, merge sort, memoized Fibonacci)

Collect metrics:
- Compile time (Rust host)
- Generated code size (ELF bytes)
- Runtime on QEMU (clock cycles or wall time vs. tree-walk interpreter)

**Deliverable:** Blog post or slide deck. Plan V2 (see Stretch Paths below).

---

## Weekly Time Budget (5–7 hrs)

| Block | Hours |
|-------|-------|
| Reading + design | 2–3 hrs |
| Coding | 2–3 hrs |
| Testing + devlog | 1 hr |

Keep a running devlog (Obsidian works great for this). Momentum matters more than perfection.

---

## Key Design Decisions

| Decision | Recommended Default |
|----------|-------------------|
| Target word size | RV64 (64-bit pointers, simpler for doubles) |
| Value representation | Unboxed `i64` + NaN-boxed doubles (or fully boxed to start) |
| Closures | Environment structs; hidden `env_ptr` parameter |
| Stack frames | `s0` as frame pointer; standard prologue/epilogue |
| I/O | `lox_print()` in runtime; called from generated code |
| GC roots | Explicit roots list passed at collection sites |

---

## Core References

| Resource | When to Use |
|----------|-------------|
| *Crafting Interpreters* — Nystrom | Phases 1–2 (interpreter + VM) |
| *The RISC-V Reader* — Patterson & Waterman | Phase 2 (ISA fundamentals) |
| RISC-V psABI spec | Phases 3–4 (calling convention details) |
| *Engineering a Compiler* — Cooper & Torczon | Phase 5 (optimizations, SSA) |
| Godbolt.org (RISC-V target) | Throughout (reference codegen) |
| Kaleidoscope / LLVM Tutorial | Optional — if you add an LLVM backend later |

---

## Testing Strategy

- **Golden-output tests** per feature as you add it
- **Randomized expression generator** to stress arithmetic/precedence handling
- **GC stress mode** — allocate in loops; verify no leaks, no crashes
- **Interpreter vs compiled comparison** — same inputs, same outputs

---

## Stretch Paths After Week 26

- Port to bare-metal (no OS) — UART or semihosting output
- LLVM backend — reuse your IR, emit LLVM IR → `llc` → RISC-V
- Proper linear-scan register allocation
- Arrays + strings with a small standard library
- JIT via MCJIT/ORC if you pivot from pure AOT
