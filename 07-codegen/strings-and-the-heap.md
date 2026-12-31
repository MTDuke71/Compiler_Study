# Strings and the Heap

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/variables-and-control-flow]] [[07-codegen/expressions-to-riscv]] [[lox-rs/COMPILER]] [[zettel/Z0022-stack-heap-allocation]] [[Stanford/lecture-61-globals-and-heap]] [[Stanford/lecture-69-object-layout]] [[Stanford/lecture-87-automatic-memory-management]]
- Down: [[07-codegen/hello-side-by-side]] [[07-codegen/functions-and-stack-frames]]

**Step:** 3 of [[lox-rs/COMPILER]]
**Read alongside:** Cooper & Torczon, "Code Shape" (the part on character strings)
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this step is already applied in `lox-rs`, so you can run it and change it there.
> IR, assembly, timings and program output are copied from real runs.

---

## Before You Start

Only three things from the earlier steps matter here:

1. Every Lox value is exactly 64 bits, and gets one 8-byte slot.
2. Numbers are ordinary doubles. `nil`, `false` and `true` are special "not a number" patterns.
3. The runtime (`runtime.rs`) is code that is linked into every program, such as `lox_print`.

---

## The Question

```lox
print "hello" + "!";
```

A slot has room for 8 bytes. A string can have two million. **So what goes in the slot?**

And `"hello!"` isn't written anywhere in the program. It only exists once the program runs. **So where does
it go?**

---

## The Whole Answer on One Page

The slot holds an **address**. The characters are somewhere else.

```
   slot of v0 (8 bytes)
  ┌────────────────────┐
  │ string, at 0x14988 │ ───┐
  └────────────────────┘    │
                            ▼  address 0x14988
                         ┌───────────┬───┬───┬───┬───┬───┐
                         │ length: 5 │ h │ e │ l │ l │ o │
                         └───────────┴───┴───┴───┴───┴───┘
                            8 bytes      1 byte each
```

And "somewhere else" is one of two places:

| String | When is it known? | Where it lives |
|---|---|---|
| A literal, `"hello"` | Before the program runs | In the program file |
| A result, `"hello" + "!"` | While the program runs | On the **heap**: memory the program asks Linux for |

Everything below is detail about this picture.

---

## Idea 1: A Value Can Be an Address

An address alone isn't enough. `0x14988` could just as well be a number, so it needs a mark that says
"string". There was one bit left for that:

| Value | The 64 bits |
|---|---|
| `1` | `0x3ff0000000000000` |
| `nil` | `0x7ffc000000000001` |
| `true` | `0x7ffc000000000003` |
| `"hello"` | `0xfffc000000014988` |

The string has the same "not a number" pattern as `nil`, plus the top bit. The rest is the address. Addresses
in a Linux program are too small to reach the marked bits, so nothing is lost.

This choice made the step small. All the checks from before still work without any change:

- "Is it a number?" says no, so `-"a"` and `"a" < "b"` already give the right error.
- "Is it `nil` or `false`?" says no, so every string is truthy, even `""`.

### In Assembly

```asm
    # v0 = const "hello"
    la t0, .Lstring_0            # the address
    li t1, 0xfffc000000000000    # the mark for "string"
    or t0, t0, t1                # put them together
    sd t0, 0(sp)                 # store v0
```

And the string itself, at the end of the file:

```asm
    .section .rodata             # data that never changes
    .balign 8
.Lstring_0:
    .quad 5                      # the length
    .ascii "hello"
```

You can find those bytes in the finished program. `68656c6c 6f` is `hello`:

```
 14988 05000000 00000000 68656c6c 6f000000  ........hello...
```

---

## Idea 2: `+` Finds Out What to Do While It Runs

In `x + x`, `x` can be a number now and a string later. The compiler can't know which, so the program has to
check each time:

```asm
    # v2 = add v0, v1
    ld t0, 0(sp)
    ld t1, 8(sp)
    and t2, t0, s1
    beq t2, s1, .Lnot_numbers_v2     # left isn't a number
    and t2, t1, s1
    beq t2, s1, .Lnot_numbers_v2     # right isn't a number
    ...
    fadd.d ft0, ft0, ft1             # both are: just add
    ...
.Ladded_v2:
    sd t0, 16(sp)                    # store v2
```

Those checks were already there, and they used to jump to an error. Now they jump here, at the end of the
file:

```asm
.Lnot_numbers_v2:
    mv a0, t0
    mv a1, t1
    call lox_concat                  # returns the new string in a0
    mv t0, a0
    j .Ladded_v2                     # back to where we were
```

This is a **fast path** and a **slow path**. Numbers run straight through and pay nothing extra: the loop
that adds up 10,000,000 numbers took 0.22 s before this step and takes 0.22 s now. Everything rarer jumps out
of the way.

`lox_concat` is in the runtime. If both values are strings it joins them. If not, it stops with `Operands must
be two numbers or two strings.`

The IR didn't change at all. It is still `v2 = add v0, v1`, because "add" in Lox means both.

---

## Idea 3: Memory for Things That Don't Exist Yet

The compiler gave every `v` a slot, because it could count them. It can't count strings:

```lox
while (i < n) { s = s + "x"; i = i + 1; }
```

So the runtime asks Linux for 1 MB at a time and hands it out from front to back:

```
  ┌─────────┬──────────┬─────────┬────────────────────────────┐
  │ hello!  │ hello!!  │ hello!!!│           free             │
  └─────────┴──────────┴─────────┴────────────────────────────┘
                                 ▲
                                 └── the next string goes here
```

This is called a **bump allocator**: to allocate is to move one pointer along. It takes about ten lines, and
nothing is faster.

### The Catch

It never takes anything back. In the loop above, only the last `s` is still needed. All the earlier ones are
**garbage**, and they stay.

Building one string of 20,000 characters this way uses **197 MB**. A program that uses no strings needs 11 MB,
nearly all of it for QEMU.

The interpreter doesn't have this problem, because Rust frees a `String` when its owner goes away. In a
compiled program, nobody is watching. Finding out what is still needed is the job of a **garbage collector**,
which this compiler doesn't have.

---

## Joining Makes a New String

```lox
var old = message;
message = message + "?";
print old;                  // unchanged
```

After the first line, `old` and `message` hold the same address. If `+` changed the characters in place, `old`
would change too. So a string is never changed after it has been made. That also means that copying a string
to another variable copies only 8 bytes, however long it is.

### Equal, but Not the Same Object

```lox
print "ab" + "c" == "abc";      // true
```

The two sides are at different addresses. So `lox_equal` can't compare the 64 bits. It has to compare the
lengths and then the characters.

*(The bytecode interpreter in* Crafting Interpreters *does it differently. It keeps only one copy of each
string, called **interning**. Making a string gets slower, and comparing two becomes a single instruction.)*

---

## A Surprise: Ten Times Slower

The first version was correct. Then I measured it, with release builds, three runs each:

| Program | Interpreter | Compiled, on QEMU |
|---|---|---|
| Add up 10,000,000 numbers | 2.22–2.27 s | 0.22 s |
| Compare two strings 2,000,000 times | 0.62–0.65 s | 0.13 s |
| Grow a string to 20,000 characters | **0.04 s** | **0.38–0.43 s** |

The last one was ten times slower than the interpreter. The generated code wasn't the problem. Two things in
the runtime were:

| Change | Time | Peak memory |
|---|---|---|
| First version: `memcpy` copies one byte at a time | 0.38 s | 197 MB |
| `memcpy` copies 8 bytes at a time | 0.14 s | 197 MB |
| Experiment: use the same 1 MB again and again | 0.045 s | 11 MB |

The first fix is in the code. The second was only an experiment. It works for this program because one string
is needed at a time, and it would destroy strings in any other.

But it shows something surprising: **a garbage collector can make a program faster.** Using old memory again
is cheaper than getting new memory from Linux.

It is the Advent of Code rule: measure, don't guess. Compiled code is only as fast as the runtime it calls.

---

## How It Was Checked

- **14 new programs** in `tests/compiled/`, compared with the interpreter.
- **200 random programs** that join, compare and print strings: about 10,800 lines of output, all the same.
- **26 deliberate bugs.** The tests caught 23. The other three don't change what a program prints. Two put
  data at addresses that aren't a multiple of 8, which QEMU accepts but some processors don't. The third asks
  Linux for a new 1 MB for every string.
- **An old bug turned up.** If the compiler rejected the declaration of a local, as in
  `{ fun f() {} print f; }`, it crashed on the next use of the name. Step 2 did this on 17 loxcraft programs.
  The score only says pass or fail, so a crash looked like "not supported yet". Now a crash fails the test.
- **loxcraft:** 115 of 247 programs now give the right result. It was 63.

---

## Run It

From `lox-rs/`:

```powershell
cargo run -q --bin loxc -- --stack tests/compiled/hello.lox
cargo run -q --bin loxc -- --stack tests/compiled/strings.lox
```

Then open `output/compiled/hello.s`. It is short enough to read all of it. Find the two strings at the end
first, and work backwards from there.

---

## Break It

Predict each result first. The answers are real output. Edit `output/compiled/hello.s`, then run
`wsl -e bash runtime/run.sh hello`. To start again, compile it again.

| Try | Result | Why |
|-----|--------|-----|
| Change `.quad 5` to `.quad 3` | `hel!` | The length decides where a string ends, not the characters |
| Swap `t0` and `t1` in the two `mv` lines above `call lox_concat` | `!hello` | `a0` is the left operand and `a1` the right |
| Delete the first `or t0, t0, t1` | `Operands must be two numbers or two strings.` | Without its mark, the address is a number |
| Delete both `or` lines | `0.000…00083359`, with 318 zeros | Now it is adding two *addresses*, as if they were numbers |

The last one is the best argument for tagging values. Nothing crashes, and the answer is nonsense.

**Worth modifying yourself:** `lox_equal` could first check whether the two addresses are the same. When does
that save time, and why is it still correct?

---

## Takeaways

1. **A value that doesn't fit becomes an address.** The slot stays 8 bytes.
2. **Known before running: in the file. Only known while running: on the heap.**
3. **Fast path, slow path.** Check for the common case, and move everything else out of the way.
4. **Allocating is easy. Knowing when to free is the hard part.**

## What Comes Next

**Functions** ([[07-codegen/functions-and-stack-frames]]). Everything so far lives in one stack frame, set up once. With recursion, each call needs a
frame of its own, and the calling convention stops being a formality.
