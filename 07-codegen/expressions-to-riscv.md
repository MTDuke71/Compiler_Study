# Expressions to RISC-V

## Links

- Up: [[07-codegen/README]]
- Related: [[lox-rs/COMPILER]] [[07-codegen/riscv-references]] [[05-ir/three-address-code]] [[05-ir/cfg]] [[04-semantics/resolver]] [[Stanford/lecture-63-stack-machines]] [[Stanford/lecture-65-code-generation-i]] [[Stanford/lecture-74-intermediate-code]] [[zettel/Z0003-representation]] [[zettel/Z0004-invariants]]
- Down: [[07-codegen/what-is-in-the-executable]]

**Step:** 1 of [[lox-rs/COMPILER]]
**Read alongside:** Cooper & Torczon, the chapters "Intermediate Representations" and "Code Shape"
(4 and 7 in the 3rd edition)
**Learning mode:** Read → Run → Modify → Understand

> **Status of the code:** this step is already applied in `lox-rs`, so you can run it and change it there.
> IR, assembly and program output are copied from real runs.

---

## The Question

```lox
print 1 + 2;
```

The interpreter walks the tree and does the work itself: it adds in Rust. A compiler can't add anything,
because it is finished before the program starts. **What does it write down instead, so that a processor
that has never heard of trees or Lox prints `3`?**

---

## The Whole Trip

**The tree**, as before:

```
Print
  Binary '+'
    1
    2
```

**The IR.** The tree becomes a list, and every intermediate result gets a name:

```
b0:
  v0 = const 1
  v1 = const 2
  v2 = add v0, v1
  print v2
  return
```

**The assembly.** Here is only the line `v2 = add v0, v1`:

```asm
    ld t0, 0(sp)              # load v0
    ld t1, 8(sp)              # load v1
    and t2, t0, s1            # is v0 a number?
    beq t2, s1, .Ltype_error_2
    and t2, t1, s1            # is v1 a number?
    beq t2, s1, .Ltype_error_2
    fmv.d.x ft0, t0           # move both to floating-point registers
    fmv.d.x ft1, t1
    fadd.d ft0, ft0, ft1      # the addition
    fmv.x.d t0, ft0           # move the result back
    sd t0, 16(sp)             # store v2
```

Eleven instructions, and one of them adds. Four check types and the other six move data. The rest of the
compiler project is largely about removing those ten.

---

## From Tree to List

`lower.rs` has the same shape as the interpreter's `evaluate`, with one change:

|                    | Returns                                                 |
| ------------------ | ------------------------------------------------------- |
| `evaluate(expr)` | The **value**                                     |
| `expr(expr)`     | The **name of the place** where the value will be |

```rust
            Expr::Binary { left, operator, right } => {
                let left = self.expr(left)?;
                let right = self.expr(right)?;
                // ... pick the operation ...
                let dest = self.new_vreg();
                self.instrs.push(Instr::Binary { dest, op, left, right });
                Ok(dest)
            }
```

Visiting the left side before the right used to *be* the evaluation order. Now it *becomes* the order of
the list. Precedence and parentheses have vanished: there is no `Grouping` in the IR, because the order
of the list already says everything it said.

### Virtual Registers

`v0`, `v1` and so on are **virtual registers**. There are as many as you like, and each is written once.
Real registers are scarce, but that is a problem for a later phase. Cooper & Torczon's ILOC works the
same way.

### Basic Blocks

`b0` is a **basic block**: instructions that always run together, from first to last. It ends with one
**terminator**, which says where to go next. For now the only terminator is `return` and the only block
is `b0`. In the next step, `if` and `while` add more of both, and the blocks become a control-flow graph.

Cooper & Torczon call this kind of IR a hybrid: a list inside each block, a graph between them.

---

## Every Value in 64 Bits

The interpreter has `enum Literal`, and Rust remembers which kind of value it holds. A register holds 64
bits and remembers nothing. But `1 + true` must be an error, so the bits themselves have to say what
they are.

The trick is called **NaN boxing**. A double whose exponent bits are all 1 and whose fraction isn't zero
means "not a number", and there are about 9,000 trillion such patterns. Arithmetic on RISC-V only ever
produces one of them, `0x7ff8000000000000`, though negating it can flip the sign bit. The rest are free:

| Value     | Bits                                         |
| --------- | -------------------------------------------- |
| `1`     | `0x3ff0000000000000` (an ordinary double)  |
| `0 / 0` | `0x7ff8000000000000` (the processor's NaN) |
| `nil`   | `0x7ffc000000000001`                       |
| `false` | `0x7ffc000000000002`                       |
| `true`  | `0x7ffc000000000003`                       |

So a number needs no unpacking, and testing for "not a number" takes two instructions: `and` with the
tag, then compare.

`!` shows why the order `nil`, `false`, `true` was chosen. Subtract `nil`'s bits, and exactly the two
falsey values give 0 or 1. One unsigned "less than 2" then answers the question without a single jump.

---

## Three Traps

**`>=` is not the opposite of `<`.** It is tempting to compile `a >= b` as `!(a < b)`. With NaN, both
are false:

```lox
print 0 / 0 < 1;     // false
print 0 / 0 >= 1;    // false, not true
```

Swapping the operands is safe, so `a >= b` is compiled as `b <= a`.

**Equal bits don't mean equal values.** `0 == -0` is true with different bits, and `0 / 0 == 0 / 0` is
false with the same bits. Numbers have to be compared as numbers.

**An offset has 12 bits.** `ld t0, 2048(sp)` doesn't exist. With one slot per virtual register, a program
with more than 256 of them needs a longer sequence. `many_values.lox` exists only to cross that line.

---

## The Runtime

Turning a double into text is complicated, so the compiler doesn't generate that code. It emits
`call lox_print`, and a small Rust library is linked into each program.

The agreement between the two sides is the **calling convention**: the argument goes in `a0`, the return
address in `ra`, and `sp` is a multiple of 16. Neither side sees the other's code. `call` overwrites
`ra`, which is why `lox_main` saves it first and restores it before `ret`.

The runtime uses the same formatting code as the interpreter, so `0.1 + 0.2` prints
`0.30000000000000004` in both.

---

## Perft for Compilers

`cargo test` now runs every program in `tests/compiled/` twice, through the interpreter and as RISC-V, and
compares the output, the error message and the exit code. This is perft: a trusted engine's numbers
checked against the new one's.

How far can it be trusted?

- **Random programs:** 4,000 random expressions and 40 random programs that end in errors all agreed.
- **Deliberate bugs:** I planted 16 in the compiler and runtime. The first version of the tests caught 14.
- **The two it missed** made the stack frame too small or misaligned. The output was still right, because
  nothing important lies outside `lox_main`'s frame yet. With functions, it would have overwritten the
  caller's data. A unit test now covers both.

Comparing outputs finds wrong answers. It doesn't find code that is wrong but gets away with it.

---

## Run It

From `lox-rs/`:

```powershell
cargo run -q --bin loxc -- --stack tests/compiled/milestone.lox
cargo run -q --bin loxc -- --stack tests/compiled/arithmetic.lox
```

Then open `output/compiled/milestone.ir` and `milestone.s` side by side. Each IR instruction appears as a
comment above its assembly.

---

## Break It

Predict each result first. The answers are real output.

| Try                                                                                                   | Result                                                         | Why                                                                                                         |
| ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| Change `fadd.d` to `fmul.d` in `milestone.s`, then run `wsl -e bash runtime/run.sh milestone` | `2`                                                          | From here on, only the assembly matters                                                                     |
| `print 1 + true;`                                                                                   | `Operands must be two numbers or two strings.`, exit code 70 | The same as the interpreter                                                                                 |
| The same program with the `beq` lines deleted from its `.s` file                                  | `NaN`                                                        | `true` *is* a NaN, and adding to NaN gives NaN. Without the checks, a type error becomes a wrong answer |
| Compile `examples/fib.lox`                                                                          | A list of unsupported features, exit code 65                   | Rejected before anything runs                                                                               |

**Worth modifying yourself:** the compiler knows that `v0` and `v1` in the milestone are numbers, because
it wrote the constants itself. Make `lower.rs` compute `const + const` at compile time
([[06-optimization/constant-folding]]). Which case has to be left alone, so that the program still fails
at the right moment?

---

## Takeaways

1. **Lowering is evaluation with names instead of values.**
2. **The IR ignores the machine, and the code generator ignores Lox's syntax.** That is what the IR is for.
3. **Dynamic typing has a price, and here you can count it:** four instructions of eleven.
4. **Simple first.** Every value goes through memory. That is slow, and easy to get right.
5. **Agreeing outputs are strong evidence, not proof.**

## What Comes Next

**Step 2: variables, `if` and `while`.** One block becomes many. It also raises a question that this step
avoided: each virtual register is written once, but `i = i + 1` in a loop writes `i` many times. What is
`i` in the IR?
