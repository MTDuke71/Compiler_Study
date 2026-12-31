# Calling Conventions

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/functions-and-stack-frames]] [[07-codegen/registers-are-scarce]] [[07-codegen/riscv-references]] [[Stanford/lecture-60-activation-records]]
- Down: —

**An agreement about who puts what where, so that code from different compilers can call each other.**

The processor doesn't know about functions. It has jumps and registers. Everything else about a call is a
convention, written down in a document and followed by every compiler for that system.

---

## What It Settles

| Question | RISC-V's answer |
|---|---|
| Where are the arguments? | `a0`–`a7`, then the stack |
| Where are floating-point arguments? | `fa0`–`fa7` |
| Where is the result? | `a0` (or `fa0`) |
| How does the function get back? | The address is in `ra` |
| Which registers may a function overwrite? | See below |
| What about the stack? | It grows down, and `sp` is always a multiple of 16 |

`lox-rs` passes doubles in `a0`–`a7` as well, not in `fa0`–`fa7`. A Lox value is 64 bits that *may* be a
double, so for the convention it is an integer.

---

## Who Saves a Register?

A function needs registers to work in, but its caller was using them too. There are two ways to share:

| | Registers | The rule | Good for |
|---|---|---|---|
| **Caller-saved** | `t0`–`t6`, `a0`–`a7`, `ra` | A call may destroy them. If you need the value afterwards, save it yourself | Values you're done with before the next call |
| **Callee-saved** | `s0`–`s11`, `sp` | A function must leave them as it found them | Values that have to survive calls |

Neither is better. If all were caller-saved, a loop full of calls would save and restore all the time. If all
were callee-saved, even the smallest function would have to save registers before using them.

### How `lox-rs` Uses This

- **`t0`–`t2`** hold scratch values within one IR instruction. **`t6`** handles large stack offsets.
- **`t3`–`t5`** hold temporary values that don't have to survive a call. **`s3`–`s11`** can hold values
  across calls. The function saves the ones it uses and restores them on every return.
  See [[07-codegen/registers-are-scarce]].
- **`s1`** holds the "not a number" tag and **`s2`** the stack limit. The main program sets them once. Every
  function relies on them, and none has to load them again, because the convention says that calls don't change
  them. That includes calls to the runtime, which `rustc` compiled without knowing about Lox.
- **`ra`** is saved by every function, because nearly all of them call something.

---

## An Agreement Nobody Checks

If one side breaks the rules, there is no error message. The program goes wrong later, somewhere else. A
function that forgets to restore `s1` returns normally, and then every number check in its caller is wrong.

In a chess engine, it is like make-move and unmake-move: each must undo exactly what the other did, and a
mistake shows up many moves later.

You know this from work too. A compiler for a microcontroller has its own convention, which is why libraries
built with different compilers, or with different settings, sometimes can't be linked together.
