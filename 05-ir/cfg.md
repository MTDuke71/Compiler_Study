# Control Flow Graph

## Links
- Up: [[05-ir/README]]
- Related: [[05-ir/why-ast-is-not-enough]] [[05-ir/three-address-code]] [[07-codegen/variables-and-control-flow]] [[06-optimization/data-flow]] [[Stanford/lecture-78-dataflow-analysis]] [[zettel/Z0002-control-flow]]
- Down: [[05-ir/ssa-intuition]]

**A map of every path the program could take.**

The nodes are basic blocks. The arrows say which block can run next.

---

## Basic Blocks

A basic block is a stretch of instructions that always run together: you can only enter at the top and only
leave at the bottom. In `lox-rs` the last line of a block, its **terminator**, holds all of its arrows:

| Terminator | Arrows out |
|---|---|
| `jump b1` | One |
| `branch v3, b2, b3` | Two |
| `return` | None |

So the graph isn't stored separately. The blocks and their terminators *are* the graph.

---

## Three Shapes

```
     if                  if / else                while

     b0                     b0               ┌──► b1 ───► b3
    │  │                   │  │              │    │
    │  ▼                   ▼  ▼              │    ▼
    │  b1                 b1  b2             └─── b2
    ▼  ▼                   ▼  ▼
     b2                     b3
```

Every program made from `if`, `while` and `for` is built by nesting these.

Two spots in the pictures cause most of the interesting problems in a compiler:

- **Merges:** a block with two arrows coming in, like the last block of an `if`. What do we know there? Only
  what is true on *both* paths.
- **Back edges:** an arrow to an earlier block. It is what makes a loop, and it means the block's own results
  can come back to it.

---

## What It Is For

Once the paths are explicit, questions about the program become questions about a graph:

| Question | On the graph |
|---|---|
| Can this code ever run? | Is there a path to it from the first block? |
| Is this value still needed? | Is there a path from here to a use of it? |
| Which code runs most often? | Which blocks are on a cycle? |

The answers cover all paths, including ones that never happen in practice. The graph shows that both sides of
`if (false)` exist, because it doesn't know what the condition will be. That makes its answers safe but
sometimes too careful, which is the usual price of static analysis.

It is the difference between a chess position and the game tree: a block is a position, the arrows are the
legal moves, and an analysis has to be right whichever move is played.

---

## The Point

The tree shows how the programmer nested the code. The control flow graph shows how the program can move
through it. An optimizer cares about the second.
