# Functions and Return

## Links
- Up: [[04-semantics/README]]
- Related: [[04-semantics/callables-and-native-functions]] [[lox-rs/STUDY-PLAN]] [[lox-rs/LOX-SPEC]] [[04-semantics/scope]] [[Stanford/lecture-59-activations]] [[Stanford/lecture-60-activation-records]] [[07-codegen/calling-conventions]]
- Down: [[04-semantics/closures]]

**Step:** 1B of [[lox-rs/STUDY-PLAN]] (Phase 1: Functions and Closures)
**Read alongside:** *Crafting Interpreters* Ch 10, "Function Declarations" through "Returning from Calls"
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this lesson describes commit `2584a33`. Step 1C ([[04-semantics/closures]]) has
> since replaced `execute_body`, `globals_mut` and the moving of globals, and fixed local functions.
> "Before" in this lesson means commit `d1a81ea`. Compiler errors, timings and depth limits are
> copied from real runs.

---

## The Question

Step 1A built the socket: a `LoxCallable` trait, and a call sequence that checks its inputs and then
hands over control. Only `clock()` plugged into it. This step plugs in functions written in Lox:

```lox
fun fib(n) {
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
}
print fib(25);
```

Running a body is easy, because the interpreter already executes lists of statements. The two hard
parts are at the edges:

1. **Going in:** which variables can the body see?
2. **Coming out:** how does `return` escape from wherever it happens to be?

---

## Going In: Whose Variables?

Parameters go into a fresh scope. That scope needs a parent, so that the body can find globals such
as `fib` itself. Which scope should the parent be?

The tempting answer is "whatever is current", because that is how blocks work. Try it on this:

```lox
var x = "global";
fun show() { print x; }
fun caller() { var x = "caller's own"; show(); }
caller();
```

| Parent of the new scope | Prints | Name |
|---|---|---|
| The caller's scope | `caller's own` | dynamic scope |
| The scope where `show` was written | `global` | lexical scope |

Lox is lexically scoped. The `x` in `show` means the same variable whoever calls it, and you can tell
which one by reading the source. With dynamic scope, any caller could change what a function means by
happening to have a local with the right name.

**The wrong version is hard to catch.** I built it to see. Of the 72 tests, 71 still pass, and it even
runs some programs that the correct version currently rejects (see "What Doesn't Work Yet"). One
test, `callee_does_not_see_the_callers_locals`, exists only to tell the two apart. This is the perft
lesson again: a count that matches on most positions says nothing about the rule those positions
never exercise.

### Where the Function Was Written

For now, the parent is always the **globals**. That is exactly right for functions declared at the top
level, which is every function in this step. Functions declared inside other functions need the scope
around their declaration, and that is Step 1C.

---

## Moving the Globals

The book writes `new Environment(interpreter.globals)`, and Java shares the globals by reference. In
`lox-rs`, each `Environment` *owns* its parent in a `Box`, so there is only one owner at a time. The
globals sit at the bottom of the caller's chain, and the new scope needs them too.

So they are moved across for the duration of the call, then moved back:

```
before   caller:  { y } → { globals }

during   caller:  { y } → { empty }          waiting in a Rust local variable
         current: { n } → { globals }

after    caller:  { y } → { globals }        including any changes the body made
```

```rust
    pub fn execute_body(
        &mut self,
        function: &FunctionDecl,
        arguments: Vec<Literal>,
    ) -> Result<(), Unwind> {
        // Borrow the globals from the bottom of the caller's chain.
        let globals = std::mem::replace(self.environment.globals_mut(), Environment::new());
        let mut frame = Environment::with_enclosing(globals);
        for (param, argument) in function.params.iter().zip(arguments) {
            frame.define(&param.lexeme, argument);
        }

        // `caller` waits in this Rust stack frame until the body is done.
        let caller = std::mem::replace(&mut self.environment, frame);
        let result = function.body.iter().try_for_each(|stmt| self.execute(stmt));
        let frame = std::mem::replace(&mut self.environment, caller);

        // Give the (possibly changed) globals back, however the body ended.
        *self.environment.globals_mut() = *frame.enclosing.unwrap();
        result
    }
```

Three things to notice:

- **`zip` has no length check.** It would silently ignore a mismatch. That is safe only because Step 1A
  checks arity before calling. One phase establishes the fact and the next relies on it.
- **`result` is saved, not returned early.** A `?` on that line would skip the last two steps whenever
  the body stopped early, and every `return` stops the body early. The caller would lose its locals.
  Two tests fail if you make that change.
- **Cloning the globals instead of moving them** would compile and mostly work, but changes made by the
  function would be lost. Two tests fail for that one too.

This is scaffolding. Step 1C replaces the moving with shared ownership. It is worth seeing once,
because it shows what Java's references were quietly doing.

### A Borrow-Checker Detail

`globals_mut` walks to the end of the chain. The natural way to write it is rejected:

```rust
        match &mut self.enclosing {
            Some(enclosing) => enclosing.globals_mut(),
            None => self,
        }
```

```
error[E0505]: cannot move out of `self` because it is borrowed
```

`&mut self.enclosing` borrows before the `match` picks an arm, and since one arm returns that borrow,
the compiler extends it over both. Borrowing only inside the arm that needs it is accepted:

```rust
        match self.enclosing {
            Some(ref mut enclosing) => enclosing.globals_mut(),
            None => self,
        }
```

---

## Coming Out: What Is a `return`?

`return` can fire inside any number of blocks, `if`s and loops. All of them have to stop. The old code
did this by hiding the value in an error string:

```rust
return Err(format!("__return__:{ret_val}"));
```

The unwinding part of that was right. The representation wasn't. The value has been turned into text,
so `5` and `"5"` look the same, and a function can't be turned back from text at all.

### The Options

| | How it looks | Cost |
|---|---|---|
| Third outcome: `Ok(Flow::Return(v))` | Honest: returning isn't an error | Every block and loop must check for it |
| Error path: `Err(Unwind::Return { .. })` | `?` already does the unwinding | `Err` now holds something that isn't an error |

The second is the book's approach, where `return` throws a Java exception. It is the one used here:

```rust
pub enum Unwind {
    Error(String),
    Return { value: Literal, line: usize },
}
```

`execute` and `execute_block` now fail with an `Unwind`. The code for `if`, `while` and blocks didn't
change at all, because the `?` already in it passes a `Return` outward the same way it passes an error.

**Chess analogy:** this is a beta cutoff. Deep in the search you find the answer, and every loop above
you stops without looking at its remaining moves. None of those loops needs to know why.

### The Type Does the Checking

Only statements got the new type. Expressions still fail with a plain `String`:

```rust
fn execute(&mut self, stmt: &Stmt)  -> Result<(), Unwind>
fn evaluate(&mut self, expr: &Expr) -> Result<Literal, String>
```

A call is an expression. So by the time a call is finished, a `Return` *must* have been turned into
something else, because the type of `evaluate` has no room for it. A `return` can't leak out of its
function and stop the caller too. That is an invariant the compiler checks ([[zettel/Z0004-invariants]]).

The conversion happens in one place, `LoxFunction::call`:

```rust
        match interpreter.execute_body(&self.declaration, arguments) {
            Ok(()) => Ok(Literal::Nil),                        // fell off the end
            Err(Unwind::Return { value, .. }) => Ok(value),    // caught
            Err(Unwind::Error(message)) => Err(message),       // keeps going
        }
```

Going the other way, a failed expression inside a statement has to become an `Unwind`. A small `From`
impl teaches `?` how. Without it, Rust says exactly what is missing:

```
error[E0277]: `?` couldn't convert the error to `Unwind`
  |
  |                 self.evaluate(expression)?;
  |                      --------------------^ the trait `From<String>` is not implemented for `Unwind`
```

### Nobody to Catch It

A `return` outside any function unwinds all the way to `interpret`, which reports it:

```
Runtime error: [line 2] Can't return from top-level code.
```

The spec (LOX-SEM-145) wants this caught *before* the program runs. That needs a pass over the syntax
tree, which is the resolver in Phase 2. Until then, earlier statements still run first.

---

## Declaring a Function

A declaration is an ordinary statement that builds a value and binds it to a name:

```rust
            Stmt::Function(declaration) => {
                let function = LoxFunction::new(Rc::clone(declaration));
                self.environment.define(
                    &declaration.name.lexeme,
                    Literal::Callable(Rc::new(function)),
                );
            }
```

The function value has to outlive the syntax tree it came from. In the REPL, each line's tree is thrown
away once the line has run, but the function must still work on the next line. So the name, parameters
and body moved into a `FunctionDecl` struct behind an `Rc`, and the tree and the value share it. The
alternative is to copy the whole body every time the declaration runs.

**Why recursion works:** `fib` is looked up by name when the body *runs*, not when it is declared. By
then the name is bound. The same reasoning allows two functions to call each other, whichever is
declared first.

---

## The Call Stack Was Here All Along

Nothing in the code is called a "call stack", but there is one. Each `execute_body` holds `caller` in a
local variable while it runs the body. In a recursive program those pile up on Rust's own stack.

| Activation record ([[Stanford/lecture-60-activation-records]]) | In `lox-rs` |
|---|---|
| Arguments and local variables | `frame` |
| Control link (back to the caller) | The local variable `caller` |
| Access link (to the enclosing scope) | `frame.enclosing` |
| Return address | Rust's own return address |
| Return value | `Unwind::Return { value, .. }` |

The control link and the access link point to different places. That is the lexical-versus-dynamic
question again: the control link says who called, and the access link says where names are looked up.
Dynamic scope is what you get by using the first for the second.

---

## Run It

From `lox-rs/`:

```powershell
cargo run -q --release examples/functions.lox
cargo run -q --release examples/fib.lox
```

`fib.lox` times `fib(30)`, which takes about **0.88 s** in a release build. The figures below are for the
smaller `fib(25)`.

`fib(25)` takes **0.083–0.088 s** (three runs). It makes 242,785 calls, so each one
costs about 350 ns, including the comparison and arithmetic in the body. Every call creates a
`HashMap` and allocates a `String` for the parameter name, just to hold one number. Compiled code will
do the same job by adjusting a stack pointer.

This is a better baseline than the counting loop from 1A, because almost all of the work is calls.

---

## What Doesn't Work Yet

**Functions declared inside a block or another function** can't see the locals around them:

```lox
fun makeCounter() {
    var i = 0;
    fun count() { i = i + 1; print i; }
    return count;
}
var counter = makeCounter();
counter();                      // Undefined variable 'i'.
```

A local function can't even call itself, because its own name is one of those locals:

```lox
{
    fun fact(n) { if (n < 2) return 1; return n * fact(n - 1); }
    print fact(5);              // Undefined variable 'fact'.
}
```

With dynamic scope, the second program prints `120`. It looks like a fix, but it finds `fact` only because the
caller happens to have it in scope. `makeCounter` shows why that isn't enough: when `counter()` runs,
`makeCounter` has finished, and `i` isn't in anybody's scope.

**Deep recursion crashes the interpreter.** One Lox call uses several Rust calls, and Rust's stack is
fixed in size. For `fun d(n) { if (n == 0) return 0; return 1 + d(n - 1); }` on this PC:

| Build | Deepest `d(n)` that works |
|---|---|
| Debug | 103 |
| Release | 541 |

Past that, the process dies with `thread 'main' has overflowed its stack`. It isn't a Lox error, so
the REPL can't recover from it. `fib(25)` is safe because it is only about 25 calls deep, however many
calls it makes in total.

---

## Break It

Predict each result first. The answers are real output.

| Try | Result | Why |
|-----|--------|-----|
| `fun f() {} print f();` | `nil` | Falling off the end returns `nil` |
| `fun f(a) { var a = 2; return a; } print f(1);` | `2` | Parameters and body share one scope. The resolver will reject this |
| `fun f(a, a) { return a; } print f(1, 2);` | `2` | Same reason: the second `define` overwrites the first |
| `fun f() { return clock; } print f()() > 0;` | `true` | The callee is any expression, including another call |
| `fun f() {} var g = f; fun f() {} print f == g;` | `false` | Same text, but two declarations make two objects |
| `return 5;` | `Can't return from top-level code.` | Nothing is there to catch it |

**Worth modifying yourself:** turn the stack crash into a Lox error. Count the depth in `execute_body`
and return an `Unwind::Error` past a limit. Then decide what the limit should be, given that debug
builds manage only 103. Running the interpreter in a thread with a bigger stack
(`std::thread::Builder::stack_size`) gives you room to choose.

---

## Spec Coverage

| Spec item | Rule | After this step |
|-----------|------|-----------------|
| LOX-SEM-080 | A declaration binds a function object to its name | Done |
| LOX-SEM-081 | Functions are first-class values | Done |
| LOX-SEM-082 | Arguments left to right, bound in a new environment | Done |
| LOX-SEM-085–087 | `return` with a value, without one, and falling off the end | Done |
| LOX-SEM-088–090 | Closures | Step 1C |
| LOX-SEM-145 | Top-level `return` is a compile-time error | Reported at runtime until Phase 2 |

---

## Takeaways

1. **A function body needs a parent scope, and the caller's is the wrong one.**
2. **`return` is unwinding with a value attached.** The `?` operator already knew how to unwind.
3. **Different error types for statements and expressions** let the compiler prove that a `return`
   stops at its own function.
4. **Restore state on every exit path**, not only the normal one.
5. **An interpreter borrows its host's call stack**, and inherits its limits.

## What Comes Next

**Step 1C: closures.** A function has to remember the scope it was declared in, and that scope has to
survive after the block that created it ends. Two functions may share one scope and must see each
other's changes. A `Box` with one owner can't express any of that, so `Environment` moves to
`Rc<RefCell<Environment>>`, and the moving of globals in `execute_body` disappears.
