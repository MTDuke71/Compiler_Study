# Callables and Native Functions

## Links
- Up: [[04-semantics/README]]
- Related: [[lox-rs/STUDY-PLAN]] [[lox-rs/LOX-SPEC]] [[04-semantics/scope]] [[zettel/Z0024-sum-types-and-expression-problem]] [[07-codegen/calling-conventions]] [[Stanford/lecture-69-object-layout]]
- Down: [[04-semantics/functions-and-return]]

**Step:** 1A of [[lox-rs/STUDY-PLAN]] (Phase 1: Functions and Closures)
**Read alongside:** *Crafting Interpreters* Ch 10, "Function Calls" and "Native Functions"
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this step is already applied in `lox-rs/src`, so you can run it and change it
> there. "Before" in this lesson means commit `f2ebf56`. Compiler errors and timings are copied from
> real runs.

---

## The Question

`lox-rs` can already parse this:

```lox
print clock();
```

The parser builds an `Expr::Call`. The interpreter then gives up:

```
Runtime error: Function calls not yet implemented.
```

So the missing piece is not syntax. It is a question of meaning: **when the interpreter sees
`something(...)`, what kind of thing is `something`, and what does it mean to call it?**

This lesson answers that for the simplest callable there is, a function written in Rust. By the
end, `clock()` works and calling anything that isn't callable fails with a proper error.
Functions written in Lox come next, in Step 1B, and they plug into the same socket.

---

## The Callee Is Just an Expression

The grammar rule is the first clue:

```
call → primary ( "(" arguments? ")" )*
```

Nothing there says "a function name". The left side is any expression, so all of these parse:

| Source | Callee expression | Callable at runtime? |
|--------|-------------------|----------------------|
| `clock()` | variable `clock` | yes |
| `now()` after `var now = clock;` | variable `now` | yes, same function |
| `getCallback()()` | the result of another call | depends on what it returned |
| `"text"()` | a string literal | no |
| `123()` | a number literal | no |

The parser cannot tell the good rows from the bad ones, and it shouldn't try. This is the
invariant from [[00-index/invariants]] at work: *syntax describes structure, not meaning*. Lox is
dynamically typed, so "is this callable?" can only be answered by looking at the value at runtime.

A statically typed language asks the same question earlier. In Cool, the type checker rejects a
bad call before the program runs. The check hasn't disappeared in Lox, it has moved.

**Consequence:** a function has to be a *value*, the same as `3.14` or `"hello"`. It must fit in a
variable, be passed as an argument, and come back from another call. That is what "first-class
function" means.

---

## The Design Decision: How to Store a Function

Runtime values in `lox-rs` are the `Literal` enum in [token.rs](../lox-rs/src/token.rs). It needs a
new variant. The question is what goes inside it.

### Option 1: `Box<dyn LoxCallable>`

This looks closest to the book's Java interface. It doesn't compile:

```
error[E0277]: the trait bound `dyn LoxCallable: Clone` is not satisfied
  |
  | #[derive(Debug, Clone)]
  |                 ----- in this derive macro expansion
  |     Callable(Box<dyn LoxCallable>),
  |              ^^^^^^^^^^^^^^^^^^^^ the trait `Clone` is not implemented for `dyn LoxCallable`
```

`Literal` must be `Clone`, because `Environment::get` returns `value.clone()` on every variable
read. A `Box` has one owner, so cloning it means copying the contents, and Rust doesn't know how to
copy an unknown type behind a `dyn`.

The error is pointing at something real. In Java, `now = clock` copies a *reference*, and both
names see one object. `Box` cannot express that. The faithful translation of a Java reference is a
shared pointer.

### Option 2: One Enum Variant per Kind

```rust
enum Literal {
    // ...
    NativeFunction(/* fn pointer + arity */),
    Function(Rc<LoxFunction>),
    Class(Rc<LoxClass>),
}
```

This is a sound design. Lox has a small, fixed set of callables, and that is where enums do well:
the compiler lists every `match` you forgot to update (see
[[zettel/Z0024-sum-types-and-expression-problem]]). The cost is that the call logic has to know
about every kind.

### Option 3: `Rc<dyn LoxCallable>` (Chosen)

```rust
Callable(Rc<dyn LoxCallable>),
```

- **`Rc`** makes a clone cheap: bump a counter, share the object. Same behavior as a Java reference.
- **`dyn`** lets one variant hold natives today, Lox functions in 1B, and classes in Phase 3.

| | `Box<dyn>` | Enum variants | `Rc<dyn>` |
|---|---|---|---|
| Compiles with `Literal: Clone` | no | yes | yes |
| Shares one function object | no | yes, with `Rc` inside | yes |
| Adding a new kind of callable | new `impl` | new variant, update matches | new `impl` |
| Finding *which* kind you have | hard | `match` | hard |

The last row is the price. In Phase 3, `class B < A` must check that `A` is a class, and a trait
object doesn't easily tell you. That is a problem to solve when it arrives.

This matches the choice already recorded in [[00-index/holiday-schedule-2026-12]].

### Chess Analogy

A move generator can handle piece types with a `switch`, or with a table of function pointers
indexed by piece type. The switch is the enum: every case is visible in one place. The table is
the trait object: the caller says "generate moves for this" and doesn't care what "this" is. Both
are correct, and the choice depends on whether you want the cases gathered together or kept apart.

---

## Tests First

The existing 53 tests never call anything, so they pass whether or not calls work. These go at the
end of the `tests` module in [interpreter.rs](../lox-rs/src/interpreter.rs), before its closing brace:

```rust
    // ── Callables (Step 1A) ───────────────────────────────────

    /// The error message an expression fails with.
    fn eval_err(expr_source: &str) -> String {
        eval(expr_source).expect_err("Expected a runtime error")
    }

    #[test]
    fn clock_returns_seconds_since_epoch() {
        // LOX-SEM-091. 1.7e9 is Nov 2023: catches milliseconds and "since start-up".
        match eval("clock()") {
            Ok(Literal::Number(n)) => assert!(n > 1.7e9 && n < 1.0e11, "got {n}"),
            other => panic!("Expected a number, got {other:?}"),
        }
    }

    #[test]
    fn calling_a_non_callable_is_an_error() {
        // LOX-SEM-084. One case per non-callable Literal variant.
        for callee in [r#""text""#, "123", "true", "nil"] {
            let msg = eval_err(&format!("{callee}()"));
            assert_eq!(msg, "[line 1] Can only call functions and classes.");
        }
    }

    #[test]
    fn wrong_argument_count_is_an_error() {
        // LOX-SEM-083
        assert_eq!(
            eval_err("clock(1, 2)"),
            "[line 1] Expected 0 arguments but got 2."
        );
    }

    #[test]
    fn arguments_are_evaluated_before_the_callee_is_checked() {
        // Both halves are wrong; the argument's error must win.
        assert_eq!(eval_err("123(missing)"), "Undefined variable 'missing'.");
    }

    #[test]
    fn callables_are_first_class_values() {
        // LOX-SEM-081: store it, then call it through the new name.
        assert!(!run("var now = clock; print now() > 0;"));
    }

    #[test]
    fn callables_compare_by_identity() {
        assert_eq!(eval("clock == clock"), Ok(Literal::Bool(true)));
        assert_eq!(eval("clock == nil"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn native_functions_print_as_native_fn() {
        assert_eq!(eval("clock").unwrap().to_string(), "<native fn>");
    }
```

Before the implementation: `53 passed; 7 failed`. All seven new tests fail, which shows they reach
the gap the old ones miss.

Two of them check exact messages rather than just "it errored". That matters here. A test that only
asserted *an* error would have passed against the old stub, because the stub always errors.

---

## The Implementation

### 1. The Trait: `src/callable.rs` (New File)

```rust
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::interpreter::Interpreter;
use crate::token::Literal;

/// Anything that can appear to the left of `(...)` in a Lox call.
///
/// `Debug` is a supertrait because `Literal` derives `Debug`, and a derived
/// `Debug` needs every payload to be printable. `Display` is what Lox's
/// `print` statement shows the user.
pub trait LoxCallable: fmt::Debug + fmt::Display {
    /// How many arguments the callable expects.
    fn arity(&self) -> usize;

    /// Run it. The interpreter has already checked `arguments.len()`.
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Literal>,
    ) -> Result<Literal, String>;
}

/// Native function `clock()`: seconds since the Unix epoch.
#[derive(Debug)]
pub struct Clock;

impl LoxCallable for Clock {
    fn arity(&self) -> usize {
        0
    }

    fn call(&self, _: &mut Interpreter, _: Vec<Literal>) -> Result<Literal, String> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| Literal::Number(elapsed.as_secs_f64()))
            .map_err(|_| "System clock is set before 1970.".to_string())
    }
}

impl fmt::Display for Clock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<native fn>")
    }
}
```

Two details in the signature of `call` are there for later steps:

- **`&self`, not `&mut self`.** A recursive function is called again while it is still running. With
  `&mut self` that second call would need a second exclusive borrow of the same object. `fib` in
  Step 1B depends on this.
- **`interpreter: &mut Interpreter`.** `Clock` ignores it. A Lox function will need it, because
  running its body means executing statements, and the interpreter is what does that.

### 2. Register the Module, Twice

`lox-rs` has two crate roots. [lib.rs](../lox-rs/src/lib.rs) serves the tools in `src/bin/`, and
[main.rs](../lox-rs/src/main.rs) declares its own copy of the modules for the REPL.

```rust
// lib.rs
pub mod callable;

// main.rs
mod callable;
```

If you forget the second one, `cargo test --lib` stays green while `cargo run` fails with
``unresolved import `crate::callable` ``.

### 3. The Value: `src/token.rs`

```rust
use std::fmt;
use std::rc::Rc;

use crate::callable::LoxCallable;
```

```rust
#[derive(Debug, Clone)]
pub enum Literal {
    String(std::string::String),
    Number(f64),
    Bool(bool),
    Nil,
    Callable(Rc<dyn LoxCallable>),
}

impl PartialEq for Literal {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Literal::String(a), Literal::String(b)) => a == b,
            (Literal::Number(a), Literal::Number(b)) => a == b,
            (Literal::Bool(a), Literal::Bool(b)) => a == b,
            (Literal::Nil, Literal::Nil) => true,
            // Functions have no contents to compare: same object or not equal.
            (Literal::Callable(a), Literal::Callable(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
```

And one new arm in the `Display` impl:

```rust
            Literal::Callable(c) => write!(f, "{c}"),
```

`PartialEq` is no longer derived, because the derive fails:

```
error[E0369]: binary operation `==` cannot be applied to type `&Rc<dyn LoxCallable>`
```

Rust is asking a language-design question: what does it mean for two functions to be equal? Deciding
whether two functions *behave* the same is undecidable in general, so languages compare identity
instead. `Rc::ptr_eq` does that: two values are equal if they point at the same object. So after
`var now = clock;`, `now == clock` is `true`.

### 4. The Interpreter: `src/interpreter.rs`

The imports:

```rust
use std::rc::Rc;

use crate::ast::{Expr, Stmt};
use crate::callable::Clock;
use crate::environment::Environment;
```

In `new()`, the `Nil` placeholder becomes a real value:

```rust
        // Native functions are ordinary global variables that hold a callable.
        env.define("clock", Literal::Callable(Rc::new(Clock)));
```

And the `Expr::Call` stub becomes:

```rust
            Expr::Call {
                callee,
                paren,
                arguments,
            } => {
                // 1. The callee is an expression like any other.
                let callee = self.evaluate(callee)?;

                // 2. Arguments, left to right. The first error stops the call.
                let mut args = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    args.push(self.evaluate(argument)?);
                }

                // 3. Is it callable at all?
                let Literal::Callable(function) = callee else {
                    return Err(format!(
                        "[line {}] Can only call functions and classes.",
                        paren.line
                    ));
                };

                // 4. Does the argument count match?
                if args.len() != function.arity() {
                    return Err(format!(
                        "[line {}] Expected {} arguments but got {}.",
                        paren.line,
                        function.arity(),
                        args.len()
                    ));
                }

                // 5. Hand over control.
                function.call(self, args)
            }
```

Result: `60 passed; 0 failed`.

---

## Reading the Call Sequence

The five numbered steps are the whole lesson in miniature.

**The order is part of the language.** Take `123(missing)`. Both halves are wrong. Arguments are
evaluated in step 2 and the callee is checked in step 3, so the user sees
`Undefined variable 'missing'.` Swap those two steps and only one test of the 60 notices. If an
argument had a side effect, such as an assignment, the swap would also change what a program does.
An optimizer has to preserve that order, which is the invariant *optimization never creates meaning*.

**The arity check is a contract.** Step 4 guarantees that `call` only ever sees the right number of
arguments. In Step 1B, `LoxFunction::call` can pair parameters with arguments without checking
again. One phase establishes the fact and the next relies on it ([[zettel/Z0004-invariants]]).

**`paren` finally earns its place.** The parser has been saving the closing parenthesis in every
`Expr::Call`, and nothing read it. Until now `rustc` warned about exactly that. A call has no single
operator token to blame, so the `)` provides the line number.

**`Rc` also satisfies the borrow checker.** Step 5 passes `self` mutably. If `function` were a
reference into the environment, `self` would already be borrowed, and Rust would reject the call
with E0502. `evaluate` returned a cloned `Rc`, so `function` is independent of the interpreter. The
clone is a counter increment.

---

## Run It

```lox
print clock;
print clock == clock;

var now = clock;
print now() > 0;

var start = clock();
var i = 0;
while (i < 1000000) {
  i = i + 1;
}
print "seconds for 1,000,000 iterations:";
print clock() - start;
```

Output from a release build:

```
<native fn>
true
true
seconds for 1,000,000 iterations:
0.19368529319763184
```

Lox can now time itself, so *measure, don't guess* applies inside the language too. Three runs on
this PC, one million iterations each:

| Loop body | Seconds (release) |
|-----------|-------------------|
| `i = i + 1;` | 0.207–0.215 |
| `clock; i = i + 1;` | 0.240–0.243 |
| `clock(); i = i + 1;` | 0.284–0.286 |

The table loop is written slightly differently from the one above (it compares against a variable
`N`), so its first row isn't directly comparable to 0.194. Within the table, calling `clock` costs
about 45 ns more than reading the variable, and that includes asking the operating system for the
time. The same million-iteration loop takes about 0.97 s in a debug build, five times slower, so use
`--release` for any timing.

Keep these numbers. They are the baseline for the resolver in Phase 2, and later for compiled code.

---

## Break It

Predict each result first. The answers are real output.

| Try | Result | Why |
|-----|--------|-----|
| `clock()();` | `Can only call functions and classes.` | The first call returns a number, and the second tries to call it |
| `var clock = 5; clock();` | `Can only call functions and classes.` | Natives are plain globals, so Lox code can replace them |
| `print "a" + clock;` | `Operands must be two numbers or two strings.` | Being printable doesn't make a value a string |
| `clock(1, 2);` spread over lines 1–4 | `[line 4] Expected 0 arguments but got 2.` | The line comes from the closing `)` |
| `fun f() { return 1; } f();` | `Can only call functions and classes.` | See below |

The last row is a gap, not a feature. `Stmt::Function` still binds the name to `Nil`, so the
interpreter correctly reports that `nil` isn't callable. The message is misleading until Step 1B
stores a real function there.

**Worth modifying yourself:** add a native `sqrt(x)`. It needs an arity of 1 and a decision about
what happens when `x` is a string. Outside `callable.rs`, only an import and one
`env.define` line should have to change, which is the benefit `dyn` was chosen for.

---

## The Same Idea in a Compiler

When compiled code replaces the interpreter, each step above still has to happen somewhere:

| Interpreter | Compiled RISC-V |
|-------------|-----------------|
| Evaluate the callee to a value | Load a code address into a register |
| Collect arguments in a `Vec` | Place arguments in `a0`–`a7` |
| Check it is callable, check arity | A runtime check, or nothing if the compiler proved it |
| `function.call(self, args)` | `jalr`: jump to the address in a register |
| The returned `Literal` | The result in `a0` |

If the compiler knows exactly which function is being called, it can use `jal` with a fixed target
instead. First-class functions are why a language needs the register version as well.

`dyn LoxCallable` already works this way inside the interpreter. A trait object is two pointers, one
to the data and one to a table of function addresses, and `function.call(...)` loads an address from
that table and jumps to it. It is the same dispatch-table idea as [[Stanford/lecture-69-object-layout]].

---

## A Loose End: `Literal` Is Doing Two Jobs

`Literal` began as "a constant the scanner found in the source". It is now also "any value a running
program can produce". Until today those sets were identical. `Callable` ends that: no source text
scans to a function value, yet `Token.literal` could now hold one as far as the types are concerned.

The book avoids this by using Java's `Object` for both. The cleaner Rust design is a separate `Value`
type for the interpreter, converted from `Literal` in one place. [[lox-rs/STUDY-PLAN]] says to extend
`Literal`, and this lesson follows it, because the split touches every line of the interpreter and
teaches nothing about calls. It gets more attractive in Phase 3, when instances join the enum.

---

## Spec Coverage

| Spec item | Rule | After this step |
|-----------|------|-----------------|
| LOX-SEM-081 | Functions are first-class values | Holds for natives |
| LOX-SEM-082 | Evaluate arguments left to right, bind to a new environment | Evaluation done, binding is 1B |
| LOX-SEM-083 | Wrong argument count is an error | Done |
| LOX-SEM-084 | Calling a non-callable is an error | Done |
| LOX-SEM-091 | `clock()` returns seconds since epoch | Done |

---

## Takeaways

1. **A call's left side is an expression**, so whether it is callable is a question about a value,
   answered at runtime in Lox.
2. **`Rc<dyn LoxCallable>` is how Rust spells a Java interface reference**: shared, cheap to copy,
   kind unknown to the caller.
3. **Evaluation order is observable**, even when all it changes is which error you see.
4. **Check once, then rely on it.** The interpreter verifies arity so that no callable has to.
5. **A test must be able to fail.** Asserting "some error" would have passed against the stub.

## What Comes Next

**Step 1B: function declarations and `return`.** A `LoxFunction` type wraps the data in
`Stmt::Function` and implements `LoxCallable`. (The study plan lists that type under 1A. It is held
back here because nothing could create one yet.) The interesting problem will be `return`, which has
to escape from any depth of nested blocks and loops, and currently does so by hiding a value inside
an error string.
