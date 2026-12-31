# Registers Are Scarce

## Links
- Up: [[07-codegen/README]]
- Related: [[07-codegen/functions-and-stack-frames]] [[07-codegen/calling-conventions]] [[Stanford/lecture-82-liveness-analysis]] [[Stanford/lecture-83-register-allocation]] [[lox-rs/COMPILER]]
- Down: [[zettel/Z0025-live-intervals]]

**Step 5** of [[lox-rs/COMPILER]] · Read alongside Cooper & Torczon, “Register Allocation”

## Three values, two registers

At the end of the last lesson, `add` wrote its two parameters to the stack, read them back, and
immediately wrote them to the stack again. Which trips through memory can we remove?

Start with `tests/compiled/add.lox` and look at the IR for just the function.

```lox
fun add(a, b) {
    return a + b;
}
print add(1, 2);
```

```text
function add#1, 2 parameters
b0:
  v0 = load a.0
  v1 = load b.1
  v2 = add v0, v1
  return v2
```

Read the last two lines together. Once the machine has read both inputs to the addition, what will it
still need from `v0`? Nothing. The same goes for `v1`. We can put the sum in either register.

| After this instruction | `t3` | `t4` |
|---|---|---|
| `v0 = load a.0` | 1 | free |
| `v1 = load b.1` | 1 | 2 |
| `v2 = add v0, v1` | 3 | free |
| `return v2` | free | free |

**Count how many values are needed at once.** The function names three values and needs at most two
of them at any point. That peak is called *register pressure*. The table counts the registers holding
IR values. The instructions doing the arithmetic also use scratch registers.

## Run both versions

From `lox-rs/` in PowerShell, save the first assembly listing before the second run replaces it.

```powershell
cargo run -q --bin loxc -- --stack tests/compiled/add.lox
Copy-Item output/compiled/add.s output/compiled/add-stack.s
cargo run -q --bin loxc tests/compiled/add.lox
```

Both print `3`. In the two listings, find `lox_function_1_add:`. Skip the setup and start at the first
`# v0`. Here are the instructions up to the first type check.

```text
--stack                    linear scan
ld t0, 32(sp)              ld t3, 0(sp)     # a
sd t0, 0(sp)
ld t0, 40(sp)              ld t4, 8(sp)     # b
sd t0, 8(sp)
ld t0, 0(sp)               mv t0, t3        # left operand
ld t1, 8(sp)               mv t1, t4        # right operand
```

`a` moved from `32(sp)` to `0(sp)` because the old frame reserved its first 32 bytes for temporary
values. Why four slots when the IR shows three? Lowering adds an implicit `return nil` in case the
function falls off the end. The explicit `return` makes that block unreachable. Removing the block
leaves a gap in the numbering, and the old frame still paid for it.

At `.Ladded_v2_1_add:` both the number path and the string path have left the answer in `t0`.

```text
--stack                    linear scan
sd t0, 16(sp)              mv t3, t0        # v2
ld a0, 16(sp)              mv a0, t3        # return v2
```

That last pair of moves could become `mv a0, t0`. For now the code generator handles one IR
instruction at a time. It puts `v2` where the allocator promised, then the return reads it there.

| In `add`, including setup and return | `--stack` | Linear scan |
|---|---:|---:|
| Bytes per frame | 64 | 32 |
| Loads and stores using `sp` | 12 | 6 |
| Of those, for temporary values | 6 | 0 |

The six remaining accesses save and restore `ra`, store the two incoming parameters, and read them
back. The parameters are still ordinary Lox variables. This step allocates only the `v` names.

## How the compiler made the table

Open `src/regalloc.rs`. It answers two questions before `src/codegen.rs` writes the first instruction
of a function.

### 1. When does each value have to be available?

`live_intervals` numbers the instructions, including each block's final branch, jump or return.
For each value it records where the value was made and where it was last read. That span is its
*live interval*.

```text
                      1       2       3       4
                    load a  load b   add    return
v0  t3                ●───────────────○
v1  t4                        ●───────○
v2  t3                                ●───────○
```

At instruction 3 the open circles happen first. The addition reads the inputs before writing its
result. That explains the `<=` in `active[r].1 <= interval.start`. A register whose last use is
*this* instruction is available for its output.

### 2. Where can the value live?

`Allocation::linear_scan` visits values in the order lowering created them. For each machine register
it remembers the current value and the instruction where that value's interval ends.

1. Find the first eligible register whose previous value is finished.
2. If all are busy, compare their end points with the new value's end point. Give the one that
   ends last a stack slot. This is a *spill*.
3. If an older value spilled, give its register to the new value.

We can change an earlier decision because we haven't emitted the assembly yet. A spilled value lives
in its slot for its whole interval. Each spill costs eight bytes. Choosing the latest end is a
heuristic. A value used many times in a hot loop could be expensive to spill.

Stanford's [[Stanford/lecture-83-register-allocation]] draws an edge between values that must stay
apart. In `add` the only edge is between `v0` and `v1`. Linear scan gets the same answer here by
looking at end points. With branches, a single interval may cover paths where the value is never
read. We accept that extra pressure to keep the algorithm simple.

## The call hidden inside a plus sign

Consider this function from `tests/compiled/registers.lox`.

```lox
fun join(flag) {
    return "left " + ((flag and ("a" + "b")) or "right");
}
```

When `flag` is false the result is `"left right"`. When it's true the result is `"left ab"`.
On the second path, the inner `+` calls `lox_concat`. Where is `"left "` while that happens?

| Registers | Job in this compiler |
|---|---|
| `t0`–`t2`, `t6` | Scratch space for instructions and large stack offsets |
| `t3`–`t5` | First choice for values that can die before a call |
| `s3`–`s11` | Safe across calls. Each function saves and restores the ones it uses |
| `s1`, `s2` | The NaN tag and the stack limit, set once in main |
| `a0`–`a7` | Pass arguments. The result comes back in `a0` |

The first string goes in `s3`. Even when the call is skipped, that decision is safe. Both paths
reach the outer addition with the same value in the same place.

The allocator remembers the most recent possible call **before** each read. If that call came after
the value was made, the value needs a saved register or a spill slot. This includes runtime calls
for equality, printing, making functions and possibly joining strings. An error that stops the
program never needs its caller's values again.

### See it in recursion

```powershell
cargo run -q --bin loxc ../loxcraft/benchmarks/fib.lox
```

Find these lines in `output/compiled/fib.ir`. The benchmark computes `fib(n - 2)` first.

```text
v8 = call v4(v7)  [line 3]
...                         # prepare fib(n - 1)
v13 = call v9(v12)  [line 3]
v14 = add v8, v13
```

`v8` is born **after** the first call and must survive the second. Find `mv s3, a0` after the first
`jalr t0` in `lox_function_1_fib`. Every recursive call can use that same `s3` because it saves the
incoming contents at `16(sp)` and restores them on **both** returns. It's the same obligation as
unmaking a chess move even on a cutoff.

## Where the shortcut ends

`1 + (a or b)` needs the `1` across a branch. Starting over at each block would lose it. We scan
the whole function. For loops, the current lowering puts anything needed on the next turn in a
variable and loads it again. No temporary has to survive the jump back to the test.

Suppose a future optimization moves a constant load just outside a loop. Its last use on paper
might be halfway through the body, yet the next iteration still needs it. Before making that
change, extend liveness around the back edge. See [[Stanford/lecture-82-liveness-analysis]].

## Measure it

Three runs per version under QEMU on December 31, 2026. The benchmark checks `fib(39)` against
`63245986` and prints its own elapsed time. All six checks printed `true`.

| `fib(39)` | Frame | Seconds | Median |
|---|---:|---|---:|
| `--stack` | 144 bytes | 6.19, 6.15, 6.15 | 6.15 s |
| Linear scan | 32 bytes | 5.75, 5.60, 5.59 | 5.60 s |

About 9% less elapsed time on this run. The frame shrank much more than the time did. We still
check types, look up the function, check its arity and make both recursive calls. QEMU's timings
also depend on the host machine. Compare both modes together when you try it.

## Break it

In the default `add.s` change `mv t1, t4` to `mv t1, t3` inside `lox_function_1_add`. Run
`wsl -e bash runtime/run.sh add`. The program prints `2`. Both inputs now come from `a`, so the
machine computes `1 + 1`. Both type checks pass. Compile again to restore the listing.

Then run `cargo run -q --bin loxc tests/compiled/registers.lox`. The last line prints `169`.
While the inner `sum` runs, the outer function value and its first twelve arguments all have to
survive. Only nine saved registers are available, so at least four values must spill. In fact,
as the inner call's arguments take over the registers, the allocator spills **all thirteen** outer
values. They end later than the inner arguments.

Look for `v33 = load @sum` in `registers.s`. The compiler puts the outer function value at
`136(sp)` and reloads it after the inner call. The first five slots, `0(sp)` through `32(sp)`,
are for passing arguments 9 through 13. The inner call is free to use all five because the
outer values occupy separate slots starting at `40(sp)`.

## A test that got easier by accident

`tests/compiled/big_frame.lox` used to exercise offsets above 2047 bytes. After allocation its
`big` function needs only 224 bytes. It still prints the right numbers, but a bug in the code
that handles large offsets could slip through.

Run `cargo test --test compiled large_offsets`. The test generates a function with 255 parameters
and two locals. Slot 256 starts at `256 × 8 = 2048`, one byte past the largest positive offset
in a load or store. Find `li t6, 2048` in `output/compiled/large_offsets.s`. The compiler adds it to
`sp` and uses an offset of zero from that address. The whole frame is 2,064 bytes.

It's like a perft position meant to test castling. Getting the same count is reassuring only
if castling is still legal in the position.

## Next

[[lox-rs/STUDY-PLAN#Step 3A: Class Declarations and Instances|Step 3A]] returns to the interpreter.
When `Foo()` makes a new instance, what part of the existing function-call machinery can we reuse?
