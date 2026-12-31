# Functions and Stack Frames

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/calling-conventions]] [[07-codegen/strings-and-the-heap]] [[07-codegen/variables-and-control-flow]] [[04-semantics/functions-and-return]] [[lox-rs/COMPILER]] [[Stanford/lecture-60-activation-records]]
- Down: [[07-codegen/registers-are-scarce]]

**Step:** 4 of [[lox-rs/COMPILER]]
**Read alongside:** Cooper & Torczon, "The Procedure Abstraction" (activation records and linkages)
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this step is already applied in `lox-rs`, so you can run it and change it there.
> IR, assembly, timings and program output are copied from real runs.

This is the biggest step so far. If you only have time for part of it, read up to the end of Idea 1.

---

## Before You Start

Only three things from the earlier steps matter here:

1. Every `v` and every local variable has its own slot on the stack.
2. `sp`, the stack pointer, says where those slots begin. `16(sp)` means "16 bytes above `sp`".
3. The compiler gives out the slots before the program runs.

---

## The Question

```lox
fun fib(n) {
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
}
print fib(20);
```

The compiler gives `n` one slot. But while `fib(3)` waits for `fib(2)`, both have an `n`, and they are
different. **How can one slot hold two values?**

---

## The Whole Answer on One Page

It can't. Each **call** gets a new set of slots, called a **stack frame**. This is the stack while
`fib(3)` waits for `fib(2)`, which waits for `fib(1)`:

```
   higher addresses
  ┌──────────────────────┐
  │ main program         │
  ├──────────────────────┤
  │ fib(3)   n = 3       │  144 bytes
  ├──────────────────────┤
  │ fib(2)   n = 2       │  144 bytes
  ├──────────────────────┤
  │ fib(1)   n = 1       │  144 bytes
  └──────────────────────┘ ◄── sp
   lower addresses
```

Two instructions do all of it. The first line of `fib` makes a frame, and the last one before `ret` gives it
back:

```asm
lox_function_1_fib:
    addi sp, sp, -144
    ...
    addi sp, sp, 144
    ret
```

`n` is always in the same place *measured from `sp`*. Since `sp` is different in each call, the same
instruction reaches a different `n` each time.

That is the core of this step. The rest is about how two functions pass things to each other.

---

## Idea 1: A Call Is an Agreement

This is a small function and its IR:

```lox
fun add(a, b) {
    return a + b;
}
print add(1, 2);
```

```
b0:
  v0 = function add#1
  define @add, v0
  v1 = load @add
  v2 = const 1
  v3 = const 2
  v4 = call v1(v2, v3)  [line 4]
  print v4
  return

function add#1, 2 parameters
b0:
  v0 = load a.0
  v1 = load b.1
  v2 = add v0, v1
  return v2
```

Each function starts counting at `v0` and `b0` again. A `v` belongs to one function, and no other function can
see it. So how does `add` get its arguments? Through registers, following fixed rules:

| | The caller | The function |
|---|---|---|
| **Arguments** | Puts them in `a0`, `a1`, ... `a7` | Finds them there |
| **Result** | Finds it in `a0` | Puts it in `a0` |
| **Way back** | `jalr` puts the return address in `ra` | `ret` jumps to `ra` |

In assembly, with the checks left out:

```asm
    # v4 = call v1(v2, v3)          lox_function_1_add:
    ld a0, 16(sp)                       addi sp, sp, -64
    ld a1, 24(sp)                       sd ra, 48(sp)
    ld t0, 0(t0)                        sd a0, 32(sp)       # a
    jalr t0          ─────────►         sd a1, 40(sp)       # b
                                        ...
                                        ld a0, 16(sp)       # the result
                                        ld ra, 48(sp)
                                        addi sp, sp, 64
    sd a0, 32(sp)    ◄─────────         ret
```

These rules are the **calling convention**. [[07-codegen/calling-conventions]] has the full list.

### Why `ra` Has to Be Saved

There is only one `ra`. When `fib(3)` calls `fib(2)`, the call overwrites it with the way back to `fib(3)`. If
`fib(3)` hadn't saved its own, it couldn't get back to the main program. So every function stores `ra` in its
frame first.

### Following the Standard Pays Off

I could have invented my own rules. But the runtime is compiled by `rustc`, which follows the standard ones.
Because the Lox functions do too, `clock()` is just a Rust function, and the generated code calls it like any
other.

---

## Idea 2: A Function Is a Value

```lox
var h = add;
print h(1, 2);
```

The compiler can't know what `h` holds. So a call always starts from a value, and there are two things to
check while the program runs: *is it a function*, and *does it want this many arguments*?

As with strings, the value is an address with a tag:

```
  value of add             on the heap              in the program file
  ┌───────────────────┐   ┌───────────────────┐   ┌────────────────────────┐
  │ function, at ...  │──►│ address of the    │──►│ address of the code    │
  └───────────────────┘   │ description       │   │ 2 parameters           │
                          └───────────────────┘   │ "<fn add>"             │
                                                  └────────────────────────┘
```

A call goes along both arrows, compares the number of parameters, and jumps to the code.

**Why is there a box in the middle?** Because of this:

```lox
fun make() { fun made() {} return made; }
print make() == make();                      // false
```

Each time `fun made` runs, it makes a new function, and in Lox a function is only equal to itself. The code
exists once, but there are two functions. The middle box will get more to do with closures: it is where the
captured variables would go.

### Line Numbers Reach the IR

```
Runtime error: [line 3] Expected 2 arguments but got 1.
```

The interpreter's message has a line number, so ours needs one too. That is why the `call` instruction ends
in `[line 4]`. [[05-ir/why-ast-is-not-enough]] predicted this.

---

## Idea 3: `return` Can Leave Code Behind

```lox
fun f() { return "ok"; print "never"; }
```

`return` ends a block. Whatever comes after it goes into a new block that nothing jumps to. Even `fib` had
one, after `return n;`.

`lower.rs` finds them by starting at the first block and following every arrow. Blocks it doesn't reach are
dropped. It is the first time this compiler throws code away, so it is a very small **optimization**, called
*unreachable code elimination*.

A function that reaches its end without a `return` gives `nil`, so `lower.rs` adds that `return` itself.

---

## More Than Eight Arguments

There are only eight argument registers. The rest go on the stack, at the very bottom of the caller's frame.
That is right next to the new frame, so the function knows where to look:

```
  │ caller's frame       │
  │   ...                │
  │   tenth argument     │
  │   ninth argument     │ ◄── the caller's sp
  ├──────────────────────┤
  │ the function's frame │
  │   ...                │ ◄── the function's sp
```

The compiler finds the call with the most arguments and keeps that much room free.

---

## Running Out of Stack

Every call takes a frame, and Linux gives a program 8 MB of stack. A function that calls itself forever uses
it up, and the program would crash without a message. So each function checks first:

```asm
    addi sp, sp, -144
    bltu sp, s2, .Lstack_overflow
```

`s2` holds the lowest address that is allowed. One instruction per call buys a proper error:

```
Runtime error: Stack overflow.
```

Here the compiled program is better than the interpreter, which crashes. How deep can a simple function call
itself?

| | Works | Fails |
|---|---|---|
| Interpreter (release build) | 700 | 1,000 |
| Compiled | 50,000 | 100,000 |

---

## Did It Get Faster?

| | Interpreter | Compiled, on QEMU |
|---|---|---|
| `fib(30)` | 1.2–1.5 s | 0.14 s |
| `fib(39)`, the loxcraft benchmark | 62 s (Dec 28) | 7.6 s |

`fib(39)` makes over 200 million calls. The gain is a bit less than ten times.

---

## What Doesn't Work Yet

A function can use its own variables and globals, but not the locals of the code around it:

```lox
fun outer() {
    var x = 1;
    fun inner() { print x; }
    inner();
}
```

```
[line 3] The compiler doesn't support closures yet. 'x' is a local variable outside the function.
```

`x` lives in the frame of `outer`. When `outer` returns, that frame is gone, but `inner` could still be around.
This is the problem from [[04-semantics/closures]] again, and it is why captured variables can't stay on the
stack.

It also means that a local function can't call *itself*, because its own name is a local variable outside it.

---

## How It Was Checked

- **20 new programs** in `tests/compiled/`, compared with the interpreter.
- **250 random programs** with functions calling each other: about 33,000 lines of output. 237 matched
  completely. In the other 13 the interpreter ran out of stack and crashed, and the output matched up to
  there.
- **24 deliberate bugs.** The first round missed five. Three of those were caught by tests I hadn't included
  in that round, and the other two needed new tests. Now all 24 are caught.
- **loxcraft:** 138 of 247. It was 115. The 18 that only the interpreter passes all need closures. One program
  passes *only* when compiled: the stack overflow.

---

## Run It

From `lox-rs/`:

```powershell
cargo run -q --bin loxc -- --stack tests/compiled/add.lox
cargo run -q --bin loxc -- --stack tests/compiled/recursion.lox
```

Start with `output/compiled/add.s`. Find `lox_function_1_add` and read only that function. It is about 30
lines, and most of them are the `+` you already know.

---

## Break It

Predict each result first. The answers are real output. Edit `output/compiled/add.s`, then run
`wsl -e bash runtime/run.sh add`. To start again, compile it again.

| Try | Result | Why |
|-----|--------|-----|
| In the description at the end, change `.quad 2` to `.quad 3` | `[line 4] Expected 3 arguments but got 2.` | The check happens while the program runs, using this number |
| Change `li t2, 2` to `li t2, 1` | `[line 4] Expected 2 arguments but got 2.` | The check and the message each have their own copy of the count |
| In `lox_function_1_add`, change `ld a0, 16(sp)` to `ld a0, 32(sp)` | `1` | It returns the slot of `a` instead of the sum |
| Delete `sd ra, 48(sp)` | Crash | `ret` jumps to whatever was in that slot |
| Delete the last `addi sp, sp, 64` | `3`, then a crash | The main program looks for *its* `ra` in the wrong frame |
| Change `li s2, -7340032` to `li s2, 0` | `Stack overflow.` | Now no function is allowed any stack |

**Worth modifying yourself:** `add` stores `a0` in memory, loads it into `t0`, stores it again and loads it
again before using it. Mark the loads and stores you think are unnecessary. That is what register allocation
is for.

---

## Takeaways

1. **One frame per call, not per function.** That is all recursion needs.
2. **A calling convention is an agreement** about registers. Both sides rely on it, and nobody checks it.
3. **`ra` must be saved**, because the next call overwrites it.
4. **The code exists once, but a function value is made each time `fun` runs.**

## What Comes Next

[[07-codegen/registers-are-scarce|Register allocation]]. Leave off `--stack` to see which trips through
memory disappear from `add` and how `fib` keeps a value alive across a recursive call.
