# Variables and Control Flow

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/expressions-to-riscv]] [[05-ir/cfg]] [[05-ir/ssa-intuition]] [[lox-rs/COMPILER]] [[04-semantics/resolver]] [[Stanford/lecture-80-analysis-of-loops]] [[zettel/Z0001-state]]
- Down: [[07-codegen/strings-and-the-heap]]

**Step:** 2 of [[lox-rs/COMPILER]]
**Read alongside:** Cooper & Torczon, "Intermediate Representations" (the parts on control-flow graphs and
memory models) and "Code Shape" (control-flow constructs)
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this step is already applied in `lox-rs`, so you can run it and change it there.
> IR, assembly, timings and program output are copied from real runs.

---

## Before You Start

Only three things from [[07-codegen/expressions-to-riscv]] matter here:

1. The IR is a list of simple instructions, such as `v2 = add v0, v1`.
2. Each `v` is written by exactly one instruction.
3. The assembly for each one is: load from the stack, do the work, store to the stack.

---

## The Question

```lox
var i = 0;
while (i < 3) i = i + 1;
print i;
```

Each `v` is written once, but `i` changes three times. **So what is `i` in the IR?** And a list runs from top
to bottom, so **how does it go back?**

---

## The Whole Answer on One Page

This is `output/compiled/counter.ir`:

```
b0:
  v0 = const 0
  define @i, v0
  jump b1
b1:
  v1 = load @i
  v2 = const 3
  v3 = lt v1, v2
  branch v3, b2, b3
b2:
  v4 = load @i
  v5 = const 1
  v6 = add v4, v5
  store @i, v6
  jump b1
b3:
  v7 = load @i
  print v7
  return
```

The same thing as a picture:

```
        b0:  i = 0
             │
             ▼
   ┌───► b1:  i < 3 ? ──── false ───► b3:  print i
   │         │ true
   │         ▼
   └──── b2:  i = i + 1
```

Two new ideas do all the work: **variables are places**, and **blocks say where to go next**.

---

## Idea 1: A Variable Is a Place, Not a Value

`v1` is a value. `@i` is a place that holds a value, and what it holds can change. Two instructions connect
them:

| Instruction | Meaning |
|---|---|
| `v1 = load @i` | Read what is in `i` right now, and call that value `v1` |
| `store @i, v6` | Put `v6` in `i` |

So nothing about `v` had to change. `v4` and `v1` both came from `i`, but they are different values with
different names, read at different moments.

There are two kinds of place:

| | Written as | Where it lives | Can it be missing? |
|---|---|---|---|
| Local | `x.0`, `x.1` | A slot on the stack | No, the resolver has checked |
| Global | `@i` | A fixed address | Yes, so it is checked at runtime |

### The Number After a Local

```lox
{ var x = 1; { print x; var x = 2; print x; } }
```

```
  store x.0, v0
  v1 = load x.0
  print v1
  ...
  store x.1, v2
  v3 = load x.1
  print v3
```

Two variables named `x` become `x.0` and `x.1`, and the scopes are gone. This is where the resolver's work
pays off: its depth tells `lower.rs` which `x` is meant. The interpreter needed a chain of scopes while the
program ran. The compiled program just has two slots.

### Undefined Globals

`print missing;` has to fail at the moment it runs, after everything before it has printed. So every global
starts out holding a special bit pattern that no Lox value uses. Loading a global compares against it:

```asm
    # v1 = load @i
    la t1, lox_global_i          # the address of i
    ld t0, 0(t1)                 # what is in it
    beq t0, s1, .Lundefined_i    # not defined yet?
    sd t0, 8(sp)                 # store v1
```

The `lox_global_` prefix is there for a reason you know from work: without it, a Lox variable called `ra` or
`main` could clash with a name that means something to the assembler or the linker.

---

## Idea 2: Every Block Ends by Saying Where to Go

A block runs from its first instruction to its last. Its last line, the **terminator**, picks the next block:

| Terminator | Meaning |
|---|---|
| `jump b1` | Always go to `b1` |
| `branch v3, b2, b3` | Go to `b2` if `v3` is truthy, otherwise to `b3` |
| `return` | Stop |

`while` and `if` no longer exist after this point. They have become shapes:

| Lox | Shape |
|---|---|
| `if (c) A` | Branch around A |
| `if (c) A else B` | Branch to A or B, then both jump to the same block |
| `while (c) A` | A test, a body, and a jump **back** to the test |
| `for (...)` | The parser already turns it into a `while` |

A loop is nothing more than a jump to an earlier block. The test needs a block of its own because every turn
comes back to it, and `var i = 0` must not run again.

### In Assembly

```asm
    # branch v3, b2, b3
    ld t0, 24(sp)
    sub t0, t0, s1               # is v3 nil or false?
    addi t0, t0, -1
    sltiu t0, t0, 2
    bnez t0, .Lb3                # yes: leave the loop
.Lb2:                            # no: carry on into the body
```

There is no jump to `b2`, because it comes next anyway. The processor simply continues.

### Filling In the Jumps Later

When `lower.rs` finishes `b0`, block `b3` doesn't exist yet, so the branch can't name it. The code builds
the blocks first and adds the terminators afterwards, when all the numbers are known. Compiler books call
this **backpatching**.

---

## `and` and `or` Are Really `if`

`nil or 5` gives `5`. `1 or 5` gives `1`, and the right side must not run at all. So this isn't an
instruction like `add`. It is a branch:

```
b0:
  v0 = const nil
  store or.0, v0
  branch v0, b2, b1
b1:
  v1 = const 5
  store or.0, v1
  jump b2
b2:
  v2 = load or.0
  print v2
  return
```

The result comes from `b0` *or* `b1`. A `v` can only be written in one place, so the compiler invents a
variable, `or.0`, and both blocks store into it. This "one value from two places" problem is the reason SSA
has something called a phi. [[05-ir/ssa-intuition]] picks it up from here.

---

## A Bug That Wasn't in the Compiler

The first version crashed on any program with more than one global. The assembly was correct:

```asm
    la t1, lox_global_ra
```

The *linker* had replaced it with something shorter:

```asm
    addi t1, gp, -2008
```

This trick is called **linker relaxation**. Register `gp`, the global pointer, is supposed to hold an address
in the middle of the global data, so that nearby variables are one short instruction away. Setting `gp` is the job of
the startup code. Normally the C library does it. Here the startup code is `_start` in `runtime.rs`, and it
didn't, so `gp` was 0.

The assembly file couldn't have shown this. The disassembly did. When correct-looking code crashes, look at
what the processor really gets.

---

## How It Was Checked

- **15 new programs** in `tests/compiled/`, compared with the interpreter.
- **120 random programs** with nested scopes, `if`, loops, `and` and `or`: about 4,000 lines of output, all
  the same.
- **19 deliberate bugs.** The tests caught 17. The other two needed new tests: `and` nested on the right-hand
  side of `and`, and variables sharing stack slots with virtual registers (`slots_apart.lox`).

---

## Did It Get Faster?

Adding up the numbers from 1 to 10,000,000 in a loop, release builds, three runs each:

| | Seconds |
|---|---|
| Interpreter | 2.28–2.29 |
| Compiled, on QEMU | 0.22–0.23 |

About ten times faster, with no optimization at all, and with QEMU translating RISC-V along the way. The
interpreter looks at the tree again on every turn and finds each variable by name. The compiled program
already knows what to do and where everything is.

---

## Run It

From `lox-rs/`:

```powershell
cargo run -q --bin loxc -- --stack tests/compiled/counter.lox
cargo run -q --bin loxc -- --stack tests/compiled/primes.lox
```

Open `output/compiled/counter.ir` and `counter.s` side by side. Then try drawing the picture for `primes.ir`
on paper. It has three loops inside each other, and each one is a jump backwards.

---

## Break It

Predict each result first. The answers are real output.

| Try | Result | Why |
|-----|--------|-----|
| Change `bnez` to `beqz` in `counter.s`, then run `wsl -e bash runtime/run.sh counter` | `0` | The test is upside down, so the loop ends before it starts |
| Change `j .Lb1` to `j .Lb2` instead | Runs forever (stop it with Ctrl+C) | The loop never returns to the test |
| `if (false) print later;` then `var later = 1;` | No error | The load of `later` is in a block that never runs |
| `print 1 + (2 and 3);` | `4` | `and` gives back one of its operands, not `true` |

**Worth modifying yourself:** `while` could test at the bottom of the loop instead of the top. Then each turn
would take one jump instead of a branch and a jump. What has to happen before the first turn?

---

## Takeaways

1. **A virtual register is a value. A variable is a place.** `load` and `store` go between them.
2. **A loop is a jump to an earlier block.** Nothing else is needed.
3. **Scopes are gone after lowering.** Two variables with one name become two places.
4. **`and` and `or` are control flow** that looks like arithmetic.
5. **The assembly isn't the last word.** The linker can still change it.

## What Comes Next

**Strings** ([[07-codegen/strings-and-the-heap]]): what to do with a value that doesn't fit in 8 bytes.

**Then functions.** Everything so far lives in one stack frame, set up once. With recursion, each call needs a
frame of its own, and the calling convention stops being a formality.
