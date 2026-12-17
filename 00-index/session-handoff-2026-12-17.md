# Session Handoff — 2026-12-17

## Links
- Up: [[00-index/README]]
- Related: [[00-index/curriculum-roadmap]] [[00-index/learning-log]] [[lox-rs/STUDY-PLAN]] [[lox-rs/LOX-SPEC]] [[00-index/holiday-schedule-2026-12]]

**For:** Red (PC-side Claude Code)
**From:** a WSL-side session, re-orienting after ~8 months away
**Status of everything below:** verified by running it on 2026-12-17, not recalled

---

## TL;DR

Work resumes at **`LoxCallable`** — functions and closures in `lox-rs`. The parser already
handles functions; the interpreter does not. Everything else is healthy. Two environment
papercuts are worth fixing before writing code (see [Environment](#environment-fix-these-first)).

---

## Why this handoff exists

There are **two directories** with near-identical plan documents, and only one has the work:

| Path | Contents |
|------|----------|
| `C:\Users\m_lad\Repos\Compiler_Study` | **The real project.** This repo. ~8 months of work. |
| `~/projects/compilerR/lox-riscv/` (WSL) | An empty scaffold — 6 crates, 9 lines of Rust, all comments |

Both contain a copy of `lox-riscv-compiler-plan.md`. Asking "where are we?" against the WSL path
produces a confidently wrong answer: that the project never started. It did. It's here.

The WSL scaffold is an abandoned migration, not a successor. See
[Division of labor](#division-of-labor-windows-vs-wsl) for what it was probably for.

---

## Verified current state

**Git:** `main`, tracking `origin/main`. Last commit `424e1bb`, **2026-04-19** —
*"Add Z0024 sum-types zettel, AstPrinter binary, and ADT glossary entry"*.

**`lox-rs/`** — Rust tree-walk Lox interpreter, **2,065 lines**, **zero dependencies**
(`Cargo.lock` has exactly one package entry: itself).

| File | Lines | Chapter | Status |
|------|-------|---------|--------|
| `parser.rs` | 618 | Ch 6–8 | Complete for current feature set |
| `interpreter.rs` | 425 | Ch 7–9 | Core works; **calls and closures are stubs** |
| `scanner.rs` | 362 | Ch 4 | Complete |
| `bin/dump_pipeline.rs` | 227 | — | Stage-by-stage pipeline dump tool |
| `bin/ast_printer.rs` | 137 | Ch 5 | Complete |
| `token.rs` | 85 | Ch 4 | Complete |
| `main.rs` | 81 | Ch 4 | REPL + file runner, complete |
| `ast.rs` | 74 | Ch 5–8 | Has Call/Function/Return; **no class nodes** |
| `environment.rs` | 50 | Ch 8 | Works, but clone-for-nesting won't survive closures |

**Tests: 53 passing, 0 failing** (`cargo test`, re-run 2026-12-17 — scanner 13, parser 12,
interpreter 28). Clean build: **2.1 seconds**.

**Also present:** `LOX-SPEC.md` (119 numbered spec items), `STUDY-PLAN.md` (the authoritative
next-steps doc, written 2026-04-02), `examples/demo.lox`, and `output/` holding a captured
pipeline run (`0_source.lox` → `1_tokens.txt` → `2_ast.txt` → `3_execution.txt`).

**Knowledge graph:** `00-index/`, `zettel/` (through Z0024), and `01-foundations/` through
`07-codegen/`. Stanford lecture notes through Week 8 / lecture 63.

### Where the notes lag the code

Worth knowing before you trust the graph as a progress record:

- `00-index/learning-log.md` is **empty** — it has a Links section and nothing else
- `Daily Notes/` stops at **2026-02-22**; `Weekly Notes/` stops at **2026-W05**
- But commits continue through **2026-04-19**

So roughly two months of work (the whole of `lox-rs`) is committed but never written up. If the
devlog matters, there's a backfill task hiding here. `git log` is the more accurate history.

---

## The next task

`lox-rs/STUDY-PLAN.md` names the stopping point precisely. **Read it first** — it maps each step
to *Crafting Interpreters* chapters and to zettels.

### What's stubbed

| Stub | Current behavior |
|------|------------------|
| `Stmt::Function` | Parser accepts it; interpreter binds the name to `Nil` |
| `Expr::Call` | Parser accepts it; interpreter returns an error |
| `Stmt::Return` | Hacky `__return__` string unwinding |
| `environment.rs` | HashMap scopes that clone for nesting — flagged as needing a rethink |

**Important:** all 53 tests pass *without exercising any of this*. Green tests are not evidence
the feature works. Much like a perft suite that never generates castling moves — the number
comes back clean and tells you nothing about the gap.

### Planned Step 1A

A `LoxCallable` trait, a `LoxFunction` type wrapping `Stmt::Function`, and a real native
`clock()` replacing the `Nil` placeholder.

**The open design decision** — how to represent functions as values:

| Option | Trade-off |
|--------|-----------|
| `Box<dyn LoxCallable>` | Most faithful to CI's Java interface |
| A `Literal` enum variant | Simpler, no dynamic dispatch |
| `Rc<dyn LoxCallable>` | Needed if functions are first-class and get cloned |

This is genuinely undecided and is the first thing to settle. Note it interacts with the
`environment.rs` rethink: closures need shared, not cloned, environments — so whichever
representation is chosen has to survive `Rc<RefCell<Environment>>`-style sharing.

Z0024 (sum types / ADTs) is directly relevant and was the last thing committed — plausibly
written *as* groundwork for exactly this decision.

---

## Environment — fix these first

### 1. Line endings

`git status` shows **~125 modified files**. They are **entirely CRLF/LF churn** — the diff is
exactly 34,014 insertions and 34,014 deletions, and `git diff --ignore-all-space --stat` returns
empty. **No real work is uncommitted.** The one genuinely untracked file is
`lox-riscv-compiler-plan.md`.

Cause: no `.gitattributes`, and `core.autocrlf` is unset. Every WSL session will keep fighting
every Windows session over the same 34,000 lines.

Do **not** `git checkout -- .` to tidy this without first confirming the whitespace-ignoring
diff is still empty.

### 2. Target-directory thrashing

Windows builds `x86_64-pc-windows-msvc`; WSL builds `x86_64-unknown-linux-gnu`. Both land in the
same `lox-rs/target/`, so each side invalidates the other's artifacts. At 2-second rebuilds this
is invisible — but once the bytecode VM lands and `target/` grows past its current 32 MB, it
won't be. A per-side `CARGO_TARGET_DIR` fixes it.

### 3. No CI

`.github/` contains only `copilot-instructions.md`. The plan's GitHub Actions item is still open.

---

## Division of labor: Windows vs WSL

**Decision reached this session: stay on the PC side for now.** The reasoning, so it doesn't get
relitigated:

- The `/mnt/c` performance penalty scales with I/O volume, and `lox-rs` has **zero dependencies**
  — measured clean build is 2.1 s even from WSL. The plan's "keep repos under `~/projects/`" rule
  is sound in general but doesn't bind at this scale.
- `C:\...\Compiler_Study` is the **only** location reachable from both environments. WSL reads
  `C:\` fine; Windows tools can't easily see `~/projects/`. Moving would reduce options.
- The graph is **Obsidian-shaped** — `[[wikilinks]]`, `Daily Notes/`, `zettel/`. Obsidian is a
  Windows app.
- A full Windows Rust toolchain is installed: `stable-x86_64-pc-windows-msvc` with
  `rust-analyzer`, `clippy`, `miri`, `cargo-asm`.
- All remaining Phase 1 work (functions, closures, bytecode VM) is pure Rust — no Linux tooling.

**The handoff point is Phase 2 (Week 9), the RISC-V work.** That needs
`riscv64-unknown-elf-gcc`, QEMU, and **Spike** — and Spike has no practical Windows build. These
are already installed and verified in WSL:

| Tool | WSL status |
|------|-----------|
| `riscv64-unknown-elf-gcc` | installed |
| `qemu-system-riscv64` | installed |
| `qemu-riscv64-static` | installed — **note: not** the bare `qemu-riscv64` the plan's commands call |
| `spike` | built from source, in `/usr/local/bin` |
| rustup targets | `riscv64gc-unknown-linux-gnu`, `riscv64imac-unknown-none-elf` |

When Week 9 arrives, drive those from WSL **against this same checkout**. Nothing needs to move,
and neither side has to be chosen permanently.

---

## Suggested first moves

1. Read `lox-rs/STUDY-PLAN.md` — it's the authoritative plan, more current than the roadmap.
2. Fix `.gitattributes` / `autocrlf` so the CRLF noise stops.
3. Settle the function-representation decision (the three options above).
4. Write the Step 1A tests first — `clock()` returns a number; calling a non-function errors;
   wrong arity errors. The existing 53 don't cover any of it.
5. Consider backfilling the learning log, or consciously decide to let it go.

---

## Re-verification commands

Don't trust this file if it's gone stale — it's a snapshot, and the facts above have dates on
them for a reason.

```powershell
cd C:\Users\m_lad\Repos\Compiler_Study
git log --oneline -5
git status --porcelain | Measure-Object -Line     # ~126 expected, all CRLF noise
git diff --ignore-all-space --stat                # expect EMPTY
cd lox-rs
cargo test                                        # expect 53 passed, 0 failed
```
