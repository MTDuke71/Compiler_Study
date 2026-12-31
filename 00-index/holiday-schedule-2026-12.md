# Holiday Schedule — Dec 17, 2026 to Jan 3, 2027

## Links
- Up: [[00-index/README]]
- Related: [[00-index/session-handoff-2026-12-17]] [[lox-rs/STUDY-PLAN]] [[00-index/curriculum-roadmap]] [[lox-riscv-compiler-plan]]

**Time slot:** 9–12 daily (3 hrs)
**Based on:** repo state verified 2026-12-17 (see [[00-index/session-handoff-2026-12-17]])

---

## Shape

Two halves:

1. **Dec 18–23: finish the tree-walker.** Functions, closures and the resolver in `lox-rs`
   (Crafting Interpreters Ch 10–11). These are stubbed today, behind 53 passing tests that
   never touch them.
2. **Dec 26–Jan 2: build the RISC-V compiler for a small subset of Lox.** The finished
   interpreter is the reference: every test program runs through both, and the outputs must
   match. This is perft for compilers: a trusted engine's numbers checked against the new one's.

The compiler can't come first, because the reference it is checked against has to handle
functions before compiled functions can be checked.

---

## Schedule

| Day | Date | Compilers (9–12) |
|---|---|---|
| Thu | Dec 17 | ✅ **Done.** Reopened the repo, 53 tests passing, wrote the handoff note, committed `.gitattributes` |
| Fri | Dec 18 | Crafting Interpreters (CI) Ch 10. Settle how functions are stored as values (`Rc<dyn LoxCallable>`). Write the Step 1A tests first (`clock()`, calling a non-function, wrong argument count), then `LoxCallable` and a real `clock()` |
| Sat | Dec 19 | Step 1B: function declarations, calls, and a real `return` that replaces the `__return__` hack. Tests: implicit `nil`, recursion (fib), functions as values |
| Sun | Dec 20 | Step 1C: switch environments from cloned copies to shared `Rc<RefCell<Environment>>`, then closures. Tests: `makeCounter`, two closures sharing one variable. **The hardest day** |
| Mon | Dec 21 | Cooper & Torczon (C&T) Ch 4 skim, about 1 hr. CI Ch 11: the resolver pass, with each variable's scope depth in a side table (needs expression IDs, since Rust has no object identity). Test it on the closure-binding bug that Ch 11 is built around |
| Tue | Dec 22 | Finish the resolver. C&T Ch 6 (procedure abstraction): activation records and access links are the compiled version of the closures you just built. Read the RISC-V calling convention |
| Wed | Dec 23 | C&T Ch 5. Pick the IR shape (flat three-address code or a graph of basic blocks). **Write down the compiled subset:** numbers, booleans, `nil`, arithmetic and comparison, `print`, variables, `if`/`while`, and non-capturing functions. Leave out strings, closures and classes. Decide whether numbers become integers or doubles (doubles need RISC-V's floating-point extension) |
| Thu | Dec 24 | Light. The RISC-V tools are **already installed in WSL**, so just confirm they work. Use `qemu-riscv64-static`, not `qemu-riscv64`. Give WSL its own `CARGO_TARGET_DIR` so Windows and WSL stop overwriting each other's builds. Hand-assemble a hello-world and run it |
| Fri | Dec 25 | Christmas: free day |
| Sat | Dec 26 | Code the IR data structures and turn expressions into IR. C&T Ch 7 (code shape) |
| Sun | Dec 27 | Simple translation of IR to RISC-V for arithmetic, plus a tiny runtime with `print`, linked in with gcc. C&T Ch 11 skim |
| Mon | Dec 28 | ✅ **Done** (with the work of Dec 23–27, see [[lox-rs/COMPILER]]). **MILESTONE: `print 1 + 2;` runs end to end on QEMU.** Build the test harness: run each `.lox` file through the interpreter and the compiled binary, then diff the output |
| Tue | Dec 29 | ✅ **Done.** Variables, `if` and `while` through IR and code generation, with each feature added to the harness |
| Wed | Dec 30 | ✅ **Done**, and strings too ([[07-codegen/strings-and-the-heap]], [[07-codegen/functions-and-stack-frames]]). Functions: stack frames, setup and teardown code for each call, the standard RISC-V calling rules |
| Thu | Dec 31 | ✅ Added tests for nested calls, spills and large frames. Ran the full suite and finished register allocation early |
| Fri | Jan 1 | Off, or an hour of reading if you feel like it |
| Sat | Jan 2 | ✅ Completed Dec 31. [[07-codegen/registers-are-scarce]] compares linear scan with the stack version on recursive `fib` |
| Sun | Jan 3 | Wrap-up: write a status note, fill in the empty learning log, update the handoff note and `STUDY-PLAN.md`, and set the weekend pace for when work starts |

---

**Book chapters:** the C&T numbers above are from the 2nd edition. In the 3rd edition, "Intermediate
Representations" is Ch 4, not Ch 5. Chapters 6, 7, 11 and 13 have the same subjects in both.

---

## Changes from the original draft

The first version of this schedule (made in Claude Desktop) assumed the front end was ready to
compile from. Changes after checking the repo:

- **Dropped:** the CS143 review of lexing and parsing. The scanner and parser are done and tested.
- **Moved:** C&T Ch 4 and Ch 6 now sit beside the code they explain. Ch 4 pairs with the
  resolver, and Ch 6 with closures.
- **Later:** the first end-to-end milestone moves from Dec 27 to Dec 28.
- **No longer a setup day:** Dec 24 just confirms tools that are already installed in WSL.

## What this skips from the repo's own plans

- **The bytecode VM** ([[lox-riscv-compiler-plan]] Weeks 5–6).
- **Classes and inheritance** ([[lox-rs/STUDY-PLAN]] Phases 3–4).

So this goes straight from the interpreter to the plan's Phase 3 compiler work on a subset.
That reorders the 26-week plan, on purpose.

## If it slips

The likeliest place is the shared-environment change on Dec 20. If that day runs long, push
the resolver back. Don't squeeze the closure work: compiled functions on Dec 30 depend on the
interpreter getting them right first.
