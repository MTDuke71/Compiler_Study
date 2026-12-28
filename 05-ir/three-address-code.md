# Three-Address Code

## Links
- Up: [[05-ir/README]]
- Related: [[05-ir/ssa-intuition]] [[05-ir/why-ast-is-not-enough]] [[07-codegen/expressions-to-riscv]] [[07-codegen/stack-machines]] [[Stanford/lecture-74-intermediate-code]] [[zettel/Z0003-representation]]
- Down: [[05-ir/cfg]]

**One operation per instruction, and a name for every result.**

An instruction has at most three addresses: two operands and a destination. An "address" here is a name for
a value, not a place in memory.

---

## What It Looks Like

Real output from `lox-rs`, for two programs that differ only in their parentheses:

| `print 2 + 3 * 4;` | `print (2 + 3) * 4;` |
|---|---|
| `v0 = const 2` | `v0 = const 2` |
| `v1 = const 3` | `v1 = const 3` |
| `v2 = const 4` | `v2 = add v0, v1` |
| `v3 = mul v1, v2` | `v3 = const 4` |
| `v4 = add v0, v3` | `v4 = mul v2, v3` |
| `print v4` | `print v4` |

There are no parentheses and no precedence rules. The **order of the list** and the **names** carry
everything the tree's shape used to say.

---

## Why the Names Matter

In `(1 + 2) * (1 + 2)`, the source has no way to say "the first sum". Three-address code does:

```
  v0 = const 1
  v1 = const 2
  v2 = add v0, v1
  v3 = const 1
  v4 = const 2
  v5 = add v3, v4
  v6 = mul v2, v5
```

Now the waste is visible. `v5` repeats `v2`, so an optimizer could drop `v3`, `v4` and `v5` and write
`v6 = mul v2, v2`. `lox-rs` doesn't do that yet, but the IR has made it possible to say.

It is safe because each `v` is written only once, so `v2` still holds the same value later. A variable that
can change gives no such promise. That is the problem [[05-ir/ssa-intuition]] is about.

---

## Compared With Stack Code

A stack machine (see [[Stanford/lecture-63-stack-machines]]) flattens the tree too, but leaves the results
unnamed:

| Three-address code | Stack code |
|---|---|
| `v2 = add v0, v1` | `add` |
| Says where its operands are | Takes whatever is on top of the stack |
| Longer | Compact, which is why bytecode often uses it |
| Easy to reorder, reuse or delete one instruction | Moving one instruction disturbs the ones around it |

---

## In the Code

`Instr` in `lox-rs/src/ir.rs` has the three addresses as fields:

```rust
    Binary { dest: VReg, op: BinaryOp, left: VReg, right: VReg },
```

Textbooks call this layout a **quadruple**: one operation and three addresses.

Two details to keep in mind:

- **Three is the usual limit, not a law.** A function call needs an operand for each argument.
- **One IR instruction isn't one machine instruction.** `add` becomes eleven RISC-V instructions in `lox-rs`,
  because Lox has to check types first. How much an IR instruction should hide is a design choice.

---

## The Point

Three-address code is a tree with its order decided and its intermediate results named. Everything that
optimizes the program later depends on those two things.
