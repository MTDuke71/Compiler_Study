# The Resolver

## Links
- Up: [[04-semantics/README]]
- Related: [[04-semantics/closures]] [[04-semantics/scope]] [[04-semantics/symbol-tables]] [[lox-rs/STUDY-PLAN]] [[lox-rs/LOX-SPEC]] [[Stanford/lecture-44-scope]] [[Stanford/lecture-45-symbol-tables]] [[zettel/Z0004-invariants]] [[zettel/Z0005-compiler-phases]]
- Down: [[07-codegen/expressions-to-riscv]]

**Step:** 2A and 2B of [[lox-rs/STUDY-PLAN]] (Phase 2: Variable Resolution)
**Read alongside:** *Crafting Interpreters* Ch 11, "Resolving and Binding"
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this step is already applied in `lox-rs/src`, so you can run it and change it
> there. "Before" in this lesson means commit `efbbb36`. Timings and program output are copied from real
> runs.

---

## The Question

Step 1C ended with this program:

```lox
var a = "global";
{
    fun showA() { print a; }
    showA();                  // global
    var a = "block";
    showA();                  // block  ← wrong
}
```

One line of code, `print a;`, meant two different variables. Under lexical scope, a name's meaning
depends only on where it is written, and that line didn't move. **So why did the interpreter have to
wait until runtime to find out, and why did it get two answers?**

---

## The Same Question, Asked Too Often

The interpreter searched for `a` every time the line ran: this scope, then the one around it, and so on
to the globals. The closure shares the block's scope, and that scope gained an `a` between the calls. The
search was correct each time. The mistake was searching again.

The fix is to search **once, before the program runs**, and write down the answer. That is a new phase:

```
source → Scanner → tokens → Parser → tree → Resolver → same tree, names settled → Interpreter
```

It fits the central idea of this repository: a compiler is a pipeline that progressively removes
ambiguity. The parser removed ambiguity about structure. The resolver removes ambiguity about names.
The interpreter no longer has a question to answer, only an instruction to follow.

---

## What Gets Written Down

For each use of a local variable, one number: **how many scopes outward it lives**.

```lox
{
    var a = 1;
    {
        fun f(b) { return a + b; }
    }
}
```

Inside `f`, `b` has depth 0 (f's own scope). `a` has depth 2: out of f's scope, out of the inner block,
into the outer block.

If no local scope has the name, there is no number, and the variable is taken to be **global**. Globals
are deliberately left to runtime (LOX-SEM-142). That is why a function can use a global that is defined
later, and why each line in the REPL can use names from earlier lines.

### Where to Store It

| Option | Problem |
|---|---|
| A table keyed by the expression's address | In the REPL, a tree is freed after its line runs, and a later one can reuse the address |
| A table keyed by an ID from the parser | Each REPL line gets a new parser. Its IDs would restart at zero and clash with functions still alive from earlier lines |
| In the tree itself | The tree has to be changed after it is built |

The book uses a table keyed by object identity, which Java gives you for free. The holiday schedule
planned the second option. I chose the third:

```rust
    Variable {
        name: Token,
        depth: Option<usize>,
    },
```

The answer lives exactly as long as the code it belongs to, and reading it costs nothing. The resolver
takes `&mut [Stmt]` and the interpreter takes `&[Stmt]`, so Rust guarantees that only the resolver can
change it.

---

## The Resolver: Walking Without Running

The resolver visits every node once and keeps a stack of the scopes it is currently inside:

```rust
pub struct Resolver {
    scopes: Vec<HashMap<String, bool>>,
    in_function: bool,
    errors: Vec<String>,
}
```

This is the symbol table from [[Stanford/lecture-45-symbol-tables]]. Enter a scope and push, leave it and
pop. Finding a depth is one search from the inside out:

```rust
    fn depth_of(&self, name: &Token) -> Option<usize> {
        self.scopes
            .iter()
            .rev()
            .position(|scope| scope.contains_key(&name.lexeme))
    }
```

That is the interpreter's old search, moved to an earlier time and done once per *place in the source*
instead of once per *execution*.

It looks like the interpreter, with two differences that are typical of static analysis:

| | Interpreter | Resolver |
|---|---|---|
| `if` | Runs one branch | Visits both |
| `while` | Runs the body any number of times | Visits it once |
| Function body | Runs on each call | Visits it once, at the declaration |

**Why this fixes `showA`:** the body is visited at the declaration. At that moment the block has no `a`
yet, so the answer is "global", and it stays that way.

---

## A Contract Between Two Phases

A depth only makes sense if both sides count scopes the same way. The resolver must open a scope exactly
where the interpreter does:

| Construct | Interpreter | Resolver |
|---|---|---|
| Block | `execute_block` with a new scope | push, visit, pop |
| Function call | One scope for parameters and body | push once for both |

Suppose the resolver pushed a second scope for the body. That looks reasonable, but every parameter would
be one step too far away. I tried it, and 15 of the 93 tests at the time failed.

Nothing in the types enforces this. It is an invariant held by two pieces of code that never call each
other ([[zettel/Z0004-invariants]]), and this kind is worth testing hardest. In chess-engine terms, it is
make and unmake: written separately, and useless unless they agree exactly.

If they ever disagree, `ancestor` stops with a message that blames the interpreter's own code, not the
Lox program, because a user can't cause it.

---

## Errors Without Running

Knowing the scopes makes some mistakes visible in advance:

```
[line 6] Error at 'a': Can't read local variable in its own initializer.
[line 10] Error at 'b': Already a variable with this name in this scope.
[line 13] Error at 'return': Can't return from top-level code.
```

That is the output of `examples/resolver_errors.lox`. Notice three things:

- **All three are reported**, not only the first. The resolver collects errors and carries on.
- **Nothing ran.** The first line of the file prints something, and it never appears. The exit code is 65
  (bad program), not 70 (failed while running).
- **The first error is inside `if (false)`.** The interpreter would never have found it.

The third point also works the other way. That program would have run without trouble, and now it is
rejected. A static check has to judge the code without knowing which paths will be taken. Type checkers
make the same trade.

### Why `bool`?

`var a = a;` needs three states: not declared, declared but not ready, and ready. A name is added as
`false` before its initializer is visited and becomes `true` afterwards. Finding `false` means the
variable is being used to define itself.

At global scope the same line is allowed by the resolver, and fails at runtime only if there is no
earlier `a`. Globals can be redefined, which is convenient in a REPL.

### `return` Got Simpler

In Step 1B, `Unwind::Return` carried a line number so that the interpreter could report a top-level
`return`. That can't reach it any more, so the line number is gone and the case is marked `unreachable!`.
When an earlier phase guarantees something, later phases get shorter.

---

## The Interpreter Afterwards

```rust
            Expr::Variable { name, depth } => self.scope_at(*depth).get(&name.lexeme),
```

```rust
    fn scope_at(&self, depth: Option<usize>) -> &Environment {
        match depth {
            Some(depth) => self.environment.ancestor(depth),
            None => &self.globals,
        }
    }
```

`Environment::get` and `assign` no longer search outward. They look in one scope and stop.

---

## Did It Get Faster?

Release builds, seconds, five runs of each before and ten after:

| Program | Before | After |
|---|---|---|
| `fib(30)` | 0.858–0.899 | 0.839–0.868 |
| `timing.lox`: 1 million iterations | 0.259–0.271 | 0.219–0.240 |
| The same kind of loop, eight blocks deep, using a global | 0.323–0.333 | 0.242–0.253 |

The deeper a program nests, the more it gains, since that is where the searching was. `fib` hardly
changes: `n` was always in the nearest scope, and `fib` was one step away.

**Measure, don't guess.** I called the resolver an optimization in advance, and for `fib` it barely is one.
Most of a call's cost must be elsewhere, and the likely suspect is building a `HashMap` for every scope.
The resolver's real gain is correctness.

---

## A Side Effect: Local Functions That Call Each Other

```lox
{
    fun a() { return b(); }
    fun b() { return 1; }
    print a();
}
```

| Version | Result |
|---|---|
| Step 1C | `1` |
| Now | `Undefined variable 'b'.` |

When `a`'s body is visited, `b` doesn't exist in any local scope, so it is taken to be global. This is the
same rule that fixes `showA`: later declarations don't change earlier code. You can't have one without
the other. At the top level it still works, because globals are looked up at runtime. The book's version
of Lox behaves the same way.

---

## Run It

From `lox-rs/`:

```powershell
cargo run -q --release examples/resolver.lox
cargo run -q --release examples/resolver_errors.lox
cargo run -q --bin dump_pipeline examples/resolver.lox
```

The last one now also writes `output/2b_resolved.txt`. Compare it with `2_ast.txt`: the tree is the same,
except that local variables have gained a depth.

---

## Break It

Predict each result first. The answers are real output.

| Try | Result | Why |
|-----|--------|-----|
| `fun f(a) { var a = 2; return a; } print f(1);` | `Already a variable with this name in this scope.` | It printed `2` before. Parameters and body share a scope |
| `if (false) { var x = x; } print "hi";` | Error, and no `hi` | Every branch is checked |
| `fun f() { return missing; } print "runs"; f();` | `runs`, then `Undefined variable 'missing'.` | It might be a global defined later, so it can't be rejected early |
| `var a = a;` at the top level | `Undefined variable 'a'.`, at runtime | Globals aren't resolved |

**Worth modifying yourself:** make an unused local variable an error, as the book's challenge suggests.
Each scope would have to record more than a `bool`. Then decide whether an unused *parameter* should count.

---

## The Same Idea in a Compiler

Depth is half of an address. The other half would be the variable's position within its scope. With both,
the interpreter would need no names at runtime: each scope could be a plain `Vec`, and the `HashMap`,
with its hashing and string allocation, would disappear.

| Stage | How `a` is found |
|---|---|
| Before | Search every scope by name, on every use |
| Now | Go straight to the scope, then look up by name |
| Depth plus position | Go straight to the scope, then index |
| Compiled, not captured | A fixed offset from the frame pointer, or a register |

Each row does more of the work before the program starts. That is what compiling is.

---

## Spec Coverage

| Spec item | Rule | After this step |
|-----------|------|-----------------|
| LOX-SEM-140 | A resolver pass runs between parsing and interpretation | Done |
| LOX-SEM-141 | Local variables are resolved to a depth | Done |
| LOX-SEM-142 | Globals are looked up at runtime | Done |
| LOX-SEM-143 | Reading a local in its own initializer is an error | Done |
| LOX-SEM-144 | Two variables with one name in one local scope is an error | Done |
| LOX-SEM-145 | Top-level `return` is an error | Done, no longer at runtime |

---

## Takeaways

1. **If the source fixes the answer, find it once, before running.**
2. **A static pass visits every path once.** It finds mistakes that running wouldn't, and rejects some
   programs that would have run.
3. **Two phases that count the same thing are a contract.** Test the agreement, not only each side.
4. **Earlier guarantees make later phases simpler.**
5. **Correctness was the point.** The speed was a bonus, and measuring showed where it is and isn't.

## What Comes Next

This finishes Phase 2, and `lox-rs` can now serve as the trusted reference that the compiler is checked
against. [[00-index/holiday-schedule-2026-12]] goes to the compiler next: choosing the IR and writing down
the compiled subset. Classes (Phase 3 of the study plan) can wait, because that subset leaves them out.
