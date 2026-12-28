# Closures

## Links
- Up: [[04-semantics/README]]
- Related: [[04-semantics/functions-and-return]] [[04-semantics/scope]] [[lox-rs/STUDY-PLAN]] [[lox-rs/LOX-SPEC]] [[zettel/Z0022-stack-heap-allocation]] [[Stanford/lecture-60-activation-records]] [[Stanford/lecture-91-reference-counting]] [[01-foundations/language-as-state]]
- Down: [[04-semantics/resolver]]

**Step:** 1C of [[lox-rs/STUDY-PLAN]] (Phase 1: Functions and Closures)
**Read alongside:** *Crafting Interpreters* Ch 10, "Local Functions and Closures"
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this lesson describes commit `efbbb36`. The resolver ([[04-semantics/resolver]]) has
> since fixed `showA`, and now rejects the "Break It" program that redeclares a parameter.
> "Before" in this lesson means commit `2584a33`. Timings, memory figures and depth limits are
> copied from real runs.

---

## The Question

```lox
fun makeCounter() {
    var i = 0;
    fun count() { i = i + 1; return i; }
    return count;
}
var counter = makeCounter();
counter();   // 1
counter();   // 2
```

When `counter()` runs, `makeCounter` has already finished. Its scope should be gone, and `i` with it.
Yet `count` still uses `i`, and even changes it. **Where does `i` live, and who keeps it alive?**

Step 1B couldn't answer that. Every function got the globals as its parent scope, so this program
failed with `Undefined variable 'i'`.

---

## A Function Is Code Plus a Scope

The fix is one new field:

```rust
pub struct LoxFunction {
    declaration: Rc<FunctionDecl>,
    closure: Environment,
}
```

`declaration` is what the function *does*. `closure` is where its outside names *live*. The scope is
recorded when the declaration runs, and it becomes the parent of the new scope on every call:

```rust
        // The parent is where the function was declared, not who is calling.
        let scope = Environment::with_enclosing(&self.closure);
        for (param, argument) in self.declaration.params.iter().zip(arguments) {
            scope.define(&param.lexeme, argument);
        }
```

For a top-level function the recorded scope is the globals, so Step 1B's rule wasn't wrong. It was this
rule with only one possible answer.

After `makeCounter()` returns:

```
counter ──► LoxFunction
              ├─ declaration ──► the code of `count`
              └─ closure ──────► { i: 0, count } ──► { globals }
```

Nothing in the interpreter refers to makeCounter's scope any more, except the function. That is enough
to keep it alive.

---

## Shared, Not Copied

The study plan used to say "snapshot the current environment". That word is a trap. A snapshot is a
copy, and a copy is wrong. I tried it: seven of the 81 tests fail, and not only the closure tests.
Three things break:

| Program | Needs | With a copy |
|---|---|---|
| `var v = 1; fun get() { return v; } v = 2; get();` | `2` | `1`, the old value |
| One closure sets a variable, another reads it | Both see the change | Each has its own variable |
| Any recursive function | Its own name in scope | The copy was taken before the name was defined |

**A closure captures the variable, not its value.**

---

## The Refactor: Who Owns a Scope?

Before this step, each scope owned its parent in a `Box`. One owner was enough while scopes only
nested. Now a scope can be needed by the interpreter running in it, by scopes inside it, and by any
number of functions declared in it. No single one of them can be the owner.

```rust
/// A handle to a scope. Cloning it shares the scope, it does not copy it.
#[derive(Debug, Clone)]
pub struct Environment(Rc<Scope>);

struct Scope {
    values: RefCell<HashMap<String, Literal>>,
    enclosing: Option<Environment>,
}
```

- **`Rc`** allows many owners. The scope is freed when the last one lets go.
- **`RefCell`** allows changes through a shared handle. Rust normally forbids that at compile time.
  `RefCell` moves the check to runtime.

The plan calls this `Rc<RefCell<Environment>>`. Here the `RefCell` goes around the variables only,
because they are the only part that ever changes: a scope's parent is fixed when it is created. The
smaller the `RefCell`, the fewer ways there are to borrow it twice and panic.

**The AoC lesson applies:** a better data structure beats a clever algorithm. Step 1B moved the globals
between scopes on every call and moved them back afterwards. All of that is gone, and blocks and
function bodies now share one method:

```rust
    pub fn execute_block(
        &mut self,
        statements: &[Stmt],
        scope: Environment,
    ) -> Result<(), Unwind> {
        let previous = std::mem::replace(&mut self.environment, scope);
        let result = statements.iter().try_for_each(|stmt| self.execute(stmt));
        self.environment = previous;
        result
    }
```

### Did Sharing Cost Anything?

No. Release builds, seconds:

| Program | Before | After |
|---|---|---|
| `fib(30)`, 2.7 million calls | 0.877–0.886 | 0.851–0.885 |
| Counting loop in `timing.lox`, 1 million iterations | 0.341–0.345 | 0.252–0.259 |

The loop is faster mostly for an unrelated reason, as far as I can tell: assignment used to build a
new `String` for the name each time, and now it updates the value in place. I didn't measure the two
changes separately.

---

## Loops: One Variable or Many?

This surprises people in many languages:

```lox
for (var i = 0; i < 3; i = i + 1) {
    var j = i;
    fun read_i() { return i; }
    fun read_j() { return j; }
    // keep the pair from the first iteration
}
```

Afterwards, the first `read_i()` returns `3` and the first `read_j()` returns `0`.

The parser explains it. A `for` loop is rewritten into a `while` inside a block, so `var i` runs once,
outside the loop. There is one `i`, and every closure shares it. The body is a block that is entered
again on each iteration, so each `j` is a new variable in a new scope.

---

## Printing in Circles

`count` lives in makeCounter's scope, and `count` holds that same scope. The structure is a loop:

```
scope { i, count } ──► LoxFunction ──► closure ──► the same scope
```

A derived `Debug` follows that loop forever. With one in place, the test for it kills the test
run with `STATUS_STACK_OVERFLOW`. So `LoxFunction` writes its own `Debug`, which prints `<fn count>`
and stops.

---

## The Leak

The same loop has a quieter effect. `Rc` frees an object when its count reaches zero, and here the
scope and the function each keep the other's count above zero. Nothing outside can reach them, and they
are never freed.

| Program | Peak memory |
|---|---|
| Empty loop | 4.8 MB |
| 400,000 calls to a function that declares no functions | 4.8 MB |
| 100,000 calls to `makeCounter()` | 45 MB |
| 400,000 calls to `makeCounter()` | 166 MB |

About 400 bytes per call. Ordinary calls leak nothing: only running a *local function declaration* does,
whether or not the function is ever used.

This is exactly the cycle problem from [[Stanford/lecture-91-reference-counting]], in a program you can
run. The book's Java version doesn't have it, because Java's collector asks what is *reachable*, not
what is *counted*. For short scripts the leak is harmless. A real fix needs a tracing collector, which
is why the book's second interpreter, written in C, has a whole chapter on one.

---

## What Doesn't Work Yet

```lox
var a = "global";
{
    fun showA() { print a; }
    showA();                  // global
    var a = "block";
    showA();                  // block
}
```

`showA` changed its meaning between two calls. By lexical scope, the `a` inside it was settled when it was
written: the global one, both times.

The closure isn't broken. It correctly shares the block's scope. The trouble is that a scope can gain
variables after the function was declared, and the lookup starts over on every use. The source text
fixes the answer, but the interpreter works it out again at runtime and gets a different one.

The fix is to look once, before the program runs, and write the answer down. That pass is the resolver.

**Deep recursion** still overflows Rust's stack, at slightly deeper limits than before: `d(109)` in a debug
build and `d(653)` in a release build (103 and 541 before).

---

## Break It

Predict each result first. The answers are real output.

| Try | Result | Why |
|-----|--------|-----|
| `fun f() { return later; } var later = 7; print f();` | `7` | The scope is shared, so it includes later additions |
| `fun mk() { fun g() {} return g; } print mk() == mk();` | `false` | Same code, two scopes, two functions |
| `fun f(a) { fun g() { return a; } var a = 2; return g(); } print f(1);` | `2` | `var a` replaces the parameter, and `g` shares the scope |
| Call `makeCounter()` twice and use both counters | They count separately | Each call creates its own scope |

**Worth modifying yourself:** write `makeCounter` so that it returns something that can both count and
reset. Lox has no tuples or objects yet, so you have to choose how one function can do two jobs. You
will have built an object out of a closure: private state, plus operations on it. Phase 3 does the same
in the other direction.

---

## The Same Idea in a Compiler

[[zettel/Z0022-stack-heap-allocation]] says a stack frame disappears when its function returns. That is
what makes the stack cheap, and it is exactly what closures can't live with.

| Variable | Where compiled code can keep it |
|---|---|
| Never captured | A register, or the stack frame |
| Captured by a function that might outlive the call | The heap |

`lox-rs` puts every scope on the heap, so it never has to know the difference. A compiler wants to know,
because most variables are in the first row. A compiled function value then becomes a pair, a code
address and a pointer to the captured variables: `LoxFunction`'s two fields.

This is why [[00-index/holiday-schedule-2026-12]] limits the first compiled subset to functions that
don't capture anything. With no captures, the pair shrinks back to a plain address.

---

## Spec Coverage

| Spec item | Rule | After this step |
|-----------|------|-----------------|
| LOX-SEM-088 | A function captures the environment at declaration time | Done |
| LOX-SEM-089 | The closure is the parent of the function's local environment | Done |
| LOX-SEM-090 | Closures over the same variable share it | Done |
| LOX-SEM-141 | Locals are resolved to a fixed depth | Phase 2 |

---

## Takeaways

1. **A function value is code plus the scope it was declared in.**
2. **Closures capture variables, not values.** A snapshot breaks sharing, and recursion with it.
3. **Lifetime no longer follows nesting.** Once a scope can outlive its block, it needs shared ownership.
4. **Reference counting can't free cycles**, and every local function is one.
5. **Sharing the right scope isn't enough.** Lookups also have to stop at the right variable, and that is
   the resolver's job.

## What Comes Next

**Step 2A: the resolver.** A pass between the parser and the interpreter that works out, for each use of
a variable, how many scopes outward it lives. It fixes `showA`, and catches a top-level `return` before the
program runs. It is also the first real compiler pass in `lox-rs`: it studies the program without
running it.
