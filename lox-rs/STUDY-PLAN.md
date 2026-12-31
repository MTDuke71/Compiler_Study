# lox-rs Study Plan

## Links
- Up: [[README]]
- Related: [[lox-rs/LOX-SPEC]] [[lox-rs/COMPILER]] [[lox-rs/SCORECARD]] [[lox-riscv-compiler-plan]] [[00-index/curriculum-roadmap]] [[00-index/invariants]]

## Purpose

A hands-on study plan for running all of Lox in three ways: by walking the tree, as bytecode, and as RISC-V machine code. It follows *Crafting Interpreters* for the first two, and Cooper & Torczon for the third. The goal is not just to get code working, but to **understand the design decisions** and connect them back to the compiler theory in the knowledge graph.

At the end, Lox gets the few library functions it needs to solve an Advent of Code puzzle.

This plan follows the Read -> Run -> Modify -> Understand cycle from the curriculum.

---

## Current State (as of 2026-12-31)

| Part | State | Details |
|------|-------|---------|
| Scanner, parser, resolver | All of Lox except classes | Shared by everything below |
| Interpreter | 135 of 177 rules | [[lox-rs/LOX-SPEC]] says which |
| Compiler to RISC-V | 133 of 177 rules | [[lox-rs/COMPILER]] has its steps and decisions |
| Bytecode VM | Not started | Phase 5 |

Scores on the 247 loxcraft programs are in [[lox-rs/SCORECARD]].

## The Order

Decided on December 30, 2026. There is no deadline.

| | Step | Read |
|---|------|------|
| ✅ | Phases 1 and 2: functions, closures and the resolver in the interpreter | CI Ch 10-11 |
| ✅ | The compiler, steps 1 to 4: everything except closures and classes | [[lox-rs/COMPILER]] |
| ✅ | The compiler, step 5, register allocation | [[07-codegen/registers-are-scarce]] and Cooper & Torczon, "Register Allocation" |
| **Next** | Phases 3 and 4, starting with Step 3A, class declarations and instances in the interpreter | CI Ch 12-13 |
| | Phase 5: the bytecode VM, all of Lox | CI Ch 14-30 |
| | Phase 6: closures, classes and garbage collection in the compiler | What the VM taught |
| | Phase 7: a small library, and Advent of Code day 1 in Lox | |

**Why the VM comes before the rest of the compiler:** the two hardest parts left in the compiler are captured
variables and freeing memory. The book explains both step by step for the VM (Ch 25 and 26). There they can be
solved in plain Rust, with a debugger, before doing them again in assembly.

**When is Lox finished?** When every rule in [[lox-rs/LOX-SPEC]] works in the interpreter and in the compiler.
The library waits until then.

---

## The Plan

### Phase 1: Functions and Closures (Ch 10) ✅

**The big one.** This is where lox-rs goes from "calculator with variables" to "real language." Think of it like adding search to a chess engine that can only do move generation — suddenly the whole thing has a purpose.

#### Step 1A: LoxCallable Trait and Native Functions

**Goal:** Define what it means to be "callable" in Lox.

**Lesson:** [[04-semantics/callables-and-native-functions]]

**Read first:** Crafting Interpreters Ch 10, sections on "Function Calls" and "Native Functions."

**What to build:**
- A `LoxCallable` trait (or enum) with `call()` and `arity()` methods
- A `LoxFunction` type that wraps `Stmt::Function` data
- Extend `Literal` enum to hold callable values (e.g. `Literal::Function(...)`)
- Implement `clock()` as a real native function (not a Nil placeholder)

**Key design decision:** How to represent functions as values. Crafting Interpreters uses a Java interface; in Rust you'll need to choose between:
- Trait objects (`Box<dyn LoxCallable>`) — most faithful to CI
- An enum variant on `Literal` — simpler, avoids dynamic dispatch
- `Rc<dyn LoxCallable>` — needed if functions are first-class values that get cloned

**Connect to theory:**
- [[zettel/Z0005-compiler-phases]]: Functions don't change the *phases* (scan, parse, interpret), but they change what each phase must handle
- [[04-semantics/scope]]: Function parameters create a new scope — same mechanism as blocks, but parameterized

**Tests to write:**
- `clock()` returns a number
- Calling a non-function is a runtime error
- Wrong number of arguments is a runtime error

#### Step 1B: Function Declarations and Calls

**Goal:** `fun add(a, b) { return a + b; } print add(1, 2);` prints `3`.

**Lesson:** [[04-semantics/functions-and-return]]

**What to build:**
- Implement `Expr::Call` evaluation in the interpreter
- Evaluate arguments, check arity, bind parameters to a new environment
- Execute function body in that environment
- Handle `return` properly (replace the `__return__` string hack with a proper control flow mechanism)

**Key design decision:** How to handle `return`. The current `__return__` string prefix is fragile. Options:
- A `Return` struct used as a sentinel error (CI's approach) — already partially there
- A custom `Result` type with `Ok(()) | Return(Literal) | Err(String)`

**The chess analogy:** Return is like a cutoff in alpha-beta search. You're evaluating a position (executing statements), and you hit a condition that says "stop evaluating this branch, I have the answer." The unwinding is the same pattern — propagate upward until someone catches it.

**Tests to write:**
- Simple function call with return value
- Function with no return (implicit nil)
- Recursive function (fibonacci or factorial)
- Function as expression (assign to variable, pass as argument)

#### Step 1C: Closures

**Goal:** Functions capture their enclosing environment.

**Lesson:** [[04-semantics/closures]]

```lox
fun makeCounter() {
  var i = 0;
  fun count() {
    i = i + 1;
    print i;
  }
  return count;
}
var counter = makeCounter();
counter(); // 1
counter(); // 2
```

**What to build:**
- When a function is declared, keep a shared handle to the current environment (not a copy)
- When a function is called, use that environment as the parent (not the call-site environment)
- This likely means moving from `Environment` cloning to `Rc<RefCell<Environment>>` — the biggest refactor in the project

**Why this is hard:** The current `Environment` is cloned when entering a block. Closures need *shared* environments — two closures over the same variable must see each other's mutations. Clone won't cut it.

**The AoC analogy:** This is like discovering your data structure can't handle Part 2. You built a working solution for Part 1 (blocks with cloned environments), and now the requirements demand shared state. Better data structure > clever algorithm — right `Rc<RefCell<>>` enables closures without algorithmic tricks.

**Connect to theory:**
- [[04-semantics/scope]]: Closures are the most interesting scoping story — lexical scope captured at definition time
- [[01-foundations/language-as-state]]: A closure *is* a state machine: the function body is the transition function, the captured environment is the state

**Tests to write:**
- Closure captures variable from enclosing scope
- Two closures over the same variable share state
- Closure in a loop captures each iteration correctly (or doesn't — Lox has a known footgun here)

---

### Phase 2: Variable Resolution (Ch 11) ✅

**Why this exists:** Without a resolver, variable lookup walks the environment chain at runtime every time. The resolver does a static analysis pass that figures out *how many hops* each variable reference needs — like pre-computing an opening book instead of searching from scratch.

#### Step 2A: The Resolver Pass

**Goal:** A new AST walk that resolves variable references before interpretation.

**Lesson:** [[04-semantics/resolver]] (covers 2A and 2B)

**What to build:**
- A `Resolver` struct that walks the AST
- For each variable use, compute the "depth" (how many scopes out)
- Store the results in a side table (HashMap from expression to depth)
- Report errors: variable used in its own initializer, local variable never used (optional)

**Key design decision:** How to identify expressions for the side table. CI uses object identity (Java). In Rust, you'll need another approach:
- Assign each `Expr` a unique ID
- Use a `HashMap<*const Expr, usize>` (raw pointer as key)
- Thread resolution depth into the AST nodes themselves (**chosen**: IDs and pointers can clash between REPL lines)

**Connect to theory:**
- [[06-optimization/constant-folding]]: The resolver is an optimization pass — same concept, different target. Instead of folding constants, you're folding scope lookups.
- [[04-semantics/symbol-tables]]: The resolver *is* building a lightweight symbol table. Stanford's scope/symbol-table lectures directly apply here.

**Tests to write:**
- Variable used before declaration in same scope is an error
- Variable in own initializer is an error
- Top-level `return` is an error
- Nested functions resolve to correct depth

#### Step 2B: Integrate Resolver with Interpreter

**Goal:** The interpreter uses resolved depths instead of walking the chain.

**What to build:**
- `Environment::get_at(depth, name)` and `assign_at(depth, name, value)`
- Modify `Interpreter` to consult the resolution table
- Globals remain unresolved (looked up dynamically) — this is intentional

**Tests to write:**
- All existing tests still pass (regression)
- Shadowing works correctly with resolution
- Closures still work after resolution

---

> **Phases 1 and 2 are done.** Their text is kept as it was written, before the code existed.

### Compiler Step 5 ✅

[[07-codegen/registers-are-scarce]] follows `add` and `fib` through the linear scan allocator.
Use `loxc --stack` to compare the earlier assembly with the default. On December 31, the median
time for `fib(39)` on QEMU went from 6.15 s to 5.60 s. The language rules and scores stayed the same.

### Phase 3: Classes (Ch 12)

**Where Lox gets object-oriented.** This is a big chapter but the groundwork from Phase 1 (callable trait, closures) makes it tractable.

#### Step 3A: Class Declarations and Instances

**Goal:** `class Foo {} var foo = Foo(); print foo;`

**What to build:**
- New AST nodes: `Expr::Get`, `Expr::Set`, `Stmt::Class`
- Extend parser for `class` keyword, property access (`.`), property assignment
- `LoxClass` type that implements `LoxCallable` (classes are callable — calling creates instances)
- `LoxInstance` type with property storage (HashMap)
- Extend `Literal` to hold class and instance values

**Connect to theory:**
- [[07-codegen/stack-machines]]: Object layout in memory — Stanford's lectures on vtables and dispatch directly preview what's happening here at a higher level
- A class is a factory (callable that produces instances). An instance is a namespace (environment for properties).

**Tests to write:**
- Class declaration and instantiation
- Getting and setting properties
- Accessing undefined property is runtime error

#### Step 3B: Methods and `this`

**Goal:** Classes have methods; `this` binds to the instance.

**What to build:**
- Methods stored on the class (not the instance)
- When a method is accessed on an instance, bind `this` to that instance (create a new environment with `this` defined)
- `init()` method as constructor — called automatically, returns `this`

**The chess analogy:** `this` binding is like the side-to-move in a chess position. Every method "knows" which instance it's operating on, just like every evaluation function knows whose perspective to score from.

**Tests to write:**
- Method call on instance
- `this` refers to the correct instance
- `init` is called on construction
- `init` implicitly returns `this`
- `return` inside `init` returns `this` (not the value)

---

### Phase 4: Inheritance (Ch 13)

**The final chapter for the interpreter.** Lox supports single inheritance with `super`.

#### Step 4A: Superclasses

**Goal:** `class B < A { }` — B inherits A's methods.

**What to build:**
- Extend parser and AST for `< superclass` syntax
- Method resolution: look in subclass first, then superclass chain
- `super.method()` — like `this` but starts lookup in the superclass

**Connect to theory:**
- [[04-semantics/types-as-constraints]]: Inheritance creates a subtype relationship. Stanford's lectures on subtyping (Week 5) formalize exactly this.
- [[00-index/invariants]]: Behavioral substitutability — a subclass instance should work anywhere the superclass is expected.

**Tests to write:**
- Subclass inherits superclass methods
- Subclass can override methods
- `super.method()` calls the superclass version
- Superclass must be a class (not a number, string, etc.)
- Diamond problem doesn't exist (single inheritance)

---

### Phase 5: The Bytecode VM (Ch 14-30)

**The third way to run Lox.** The tree is turned into a compact list of simple instructions, and a small loop
runs them one by one. It is like replacing a chess program's list of pieces with bitboards: the rules stay the
same, but the form suits the machine better.

| Step | What | CI chapters |
|------|------|-------------|
| 5A | Instructions, a disassembler, and the loop that runs them. Expressions and `print` | 14, 15, 17, 18 |
| 5B | Strings, variables and control flow | 19-23 |
| 5C | Function calls | 24 |
| 5D | Closures: captured variables move from the stack to the heap | 25 |
| 5E | Garbage collection: mark what is still needed, free the rest | 26 |
| 5F | Classes and inheritance | 27-29 |
| 5G | Measure, then make it faster | 30 |

**What already exists:** the scanner, parser and resolver, the value format (Ch 30 ends with NaN boxing, see
`nanbox.rs`), and the test programs.

**Key design decisions:**
- **Where the bytecode comes from.** The book's VM has no tree: it goes from tokens to bytecode in one pass.
  Starting from our tree would share the parser, as the interpreter and the compiler do.
- **How instructions are stored.** Bytes, as in the book, or a Rust `enum`, which is safer but larger.
- **Who owns the objects.** Rust wants one owner, and a garbage collector wants to reach everything. An arena
  with indexes instead of pointers is the usual way out.

**Tests:** the programs in `tests/compiled/` and loxcraft can run on the VM from the first step.

**Question to answer by measuring:** `fib(39)` took 62 s in the interpreter on December 28 and 5.60 s
compiled with register allocation on December 31. Where does the VM end up? Time all three on the same day.

---

### Phase 6: The Rest of the Compiler

| Step | What | Comes from |
|------|------|------------|
| 6A | Closures | 5D |
| 6B | Classes and inheritance | Phases 3, 4 and 5F |
| 6C | Garbage collection. New question: which registers and stack slots hold values that are still needed? | 5E |

**Also needed before Lox counts as finished:** two rules in the interpreter.
- **LOX-ERR-042:** very deep recursion crashes, without a proper error. This can be done any time, for example
  with Phase 3.
- **LOX-SEM-150:** local functions are never freed. Decide how after 5E.

---

### Phase 7: A Small Library, and Advent of Code

**The final goal:** solve a day 1 puzzle in Lox. Lox can already do the logic, but it can't read a file or take
a string apart.

| Step | Native functions | Puzzle |
|------|------------------|--------|
| 7A | `readFile`, `length`, `charAt` | 2015 day 1: count parentheses |
| 7B | `toNumber` | 2017 day 1: add up matching digits. 2018 day 1, part 1: add up numbers |
| 7C | None, but a fast way to look things up, built from classes | 2018 day 1, part 2: find the first repeated total |

These functions aren't part of Lox, so they don't get rules in [[lox-rs/LOX-SPEC]].

---

## Afterwards

1. **Reflect on the architecture.** What would you change? Where did Rust fight you, and where did it help?
   Write a zettel about it.
2. **Update [[00-index/curriculum-roadmap]].** This covers the hands-on part from lexing to code generation.

### Optional Extensions (pick any that interest you)

- **Static methods** — methods that don't need `this`
- **Getters** — properties computed on access
- **Break/continue** in loops
- **String interpolation**
- **Lambda expressions** — `fun(x) { return x * 2; }` as an expression
- **Error handling** — try/catch or Result-like patterns

---

## Pacing

No deadline. These estimates are at 60-90 minutes a day, and were made before the work started:

| Phase | Estimate | Complexity |
|-------|----------|------------|
| Phase 3: Classes | 1-1.5 weeks | Medium-high (new types, method binding) |
| Phase 4: Inheritance | 0.5-1 week | Medium (builds on Phase 3) |
| Phase 5: Bytecode VM | 4 weeks, from [[lox-riscv-compiler-plan]] | High (closures and garbage collection) |
| Phases 6 and 7 | Estimate them after the VM | High, then low |

---

## How to Use This Plan

1. **Read the relevant chapter** before coding, and check the rules in [[lox-rs/LOX-SPEC]] against it
2. **Read the existing lox-rs code** for that module — understand what's already there
3. **Write tests first** for the new feature
4. **Implement** — get tests green
5. **Run the full suite** — no regressions
6. **Reflect** — what compiler concept did this exercise? Create or update a zettel if you had an insight.

This is a living document. Update it as you go.
