# Why the AST Is Not Enough

## Links
- Up: [[05-ir/README]]
- Related: [[05-ir/three-address-code]] [[05-ir/cfg]] [[01-foundations/day-04-meaning-to-representation]] [[04-semantics/resolver]] [[07-codegen/expressions-to-riscv]] [[zettel/Z0003-representation]]
- Down: [[05-ir/cfg]]

**The interpreter runs every program straight from the tree. So the tree *is* enough, as long as something
else fills in what it leaves out.**

---

## What the Interpreter Borrows

This is how `lox-rs` runs a loop:

```rust
            Stmt::While { condition, body } => {
                while is_truthy(&self.evaluate(condition)?) {
                    self.execute(body)?;
                }
            }
```

A Lox `while` works because Rust has a `while`. The tree says that there *is* a loop. It doesn't say to jump
back to the top, because Rust already knows how. The interpreter borrows more than that:

| The tree doesn't say | The interpreter borrows it from Rust |
|---|---|
| Where to jump in a loop or an `if` | Rust's own `while` and `if` |
| Which operand to compute first | The order of two lines in `evaluate` |
| Where to keep `1 + 2` while computing the rest | Local variables such as `left` and `right` |
| How to get back from a function call | Rust's call stack |

A compiled program has no Rust interpreter underneath. Each of these has to be written down, and the IR is
the place to do it.

---

## What Has to Become Visible

| Hidden in the tree | Written out in the IR |
|---|---|
| Order | The order of the list |
| Intermediate results | Names: `v0`, `v1`, ... ([[05-ir/three-address-code]]) |
| Control flow | Blocks and jumps between them ([[05-ir/cfg]]) |

`lox-rs` does the first two today. The third comes with `if` and `while` in Step 2 of [[lox-rs/COMPILER]].

Control flow hides in unexpected places. `a and b` looks like an ordinary operator, but if `a` is false, `b`
must never run. In the tree it is one node. On a processor it is a jump.

---

## What the Tree Is Better At

The tree isn't a failed IR. It is the right form for questions about the *source*:

- **Which variable does this name mean?** The resolver needs to see blocks inside blocks. In the IR, the
  nesting is gone.
- **Where is the mistake?** The tree's tokens have line numbers.

Lowering throws those away. At first the IR in `lox-rs` had no line numbers at all, and that did no harm,
because the errors it could raise don't mention a line. The interpreter's error for a bad call does
(`[line 2] Can only call functions and classes.`). Compiled functions have to match it, so since
[[07-codegen/functions-and-stack-frames]] each `call` in the IR carries its line number.

---

## The Point

A representation isn't good or bad in general. It makes some questions easy and others hard. The tree
answers "what did the programmer write?", and the IR answers "what happens, and in what order?" In a chess
engine, the same position may be kept both as a board array and as bitboards, for the same reason.
