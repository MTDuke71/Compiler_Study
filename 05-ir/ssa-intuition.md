# SSA: The Intuition

## Links
- Up: [[05-ir/README]]
- Related: [[05-ir/README]] [[05-ir/three-address-code]] [[05-ir/cfg]] [[07-codegen/variables-and-control-flow]] [[06-optimization/constant-folding]]
- Down: —

**Static single assignment: every name is written in exactly one place in the code.**

If you see `x2`, there is one line that made it. You never have to ask *which* assignment it came from.

---

## `lox-rs` Is Halfway There

Its virtual registers already follow the rule. Its variables don't, so they were kept out, in memory:

```
b1:
  v1 = load @i
  ...
b2:
  v4 = load @i
  v6 = add v4, v5
  store @i, v6
```

What is `v4`? To answer that, you have to find every `store @i` that could have run before it. That is the
question SSA wants to make easy.

---

## Straight Code Is Easy

Give each assignment a new name:

| Before | SSA |
|---|---|
| `x = 1` | `x0 = 1` |
| `x = x + 1` | `x1 = x0 + 1` |
| `print x` | `print x1` |

---

## Merges Are the Hard Part

```lox
if (c) x = 1; else x = 2;
print x;
```

The two assignments become `x0` and `x1`. Which one gets printed? It depends on the path taken. SSA adds a
special instruction for exactly this:

```
  x2 = phi(x0 from b1, x1 from b2)
  print x2
```

A **phi** means "the value from whichever block we came from". It sits at the top of a block with more than
one arrow coming in ([[05-ir/cfg]]).

`lox-rs` has already run into this problem. The result of `nil or 5` comes from one of two blocks. With no
phi available, it invents a variable, and both blocks store into it. Memory does the merging.

A loop needs a phi too, because its first block can be reached from above and from its own end:

```
b1:
  i1 = phi(i0 from b0, i2 from b2)
  v3 = lt i1, 3
  branch v3, b2, b3
b2:
  i2 = add i1, 1
  jump b1
```

`i2` is written once *in the code*, even though that line runs many times. That is what "static" means.

---

## No Phi in the Machine

Processors have no phi instruction. Before code generation, each phi is turned back into ordinary copies at
the end of the blocks that lead to it. SSA is a form for thinking about the program, not for running it.

---

## Why Bother?

With one definition per name, many optimizations become a lookup:

| Question | Without SSA | With SSA |
|---|---|---|
| Is `x` always 1 here? | Check every assignment that could reach this point | Look at the one line that defines it |
| Is this result ever used? | Search every path from here | Does the name appear anywhere else? |

---

## The Usual Route

Keeping variables in memory first isn't a beginner's shortcut. Clang gives LLVM its local variables as memory
with loads and stores, and an early LLVM pass (`mem2reg`) turns them into SSA. `lox-rs` could take the same
route: the front end stays simple, and SSA is added later, in one place.

---

## The Point

SSA moves the question "which value is this?" from every reader of a name to the one place it is defined.
Phi is the price, paid only where paths meet.
