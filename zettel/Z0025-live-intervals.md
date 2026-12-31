# Z0025 — Live intervals and register reuse

## Links
- Up: [[07-codegen/registers-are-scarce]]
- Related: [[07-codegen/calling-conventions]] [[Stanford/lecture-82-liveness-analysis]] [[zettel/Z0004-invariants]]

**Two values can share a register when neither needs the register while the other occupies it.**

```text
v0 = load a
v1 = load b
v2 = add v0, v1
return v2
```

`v0` and `v1` overlap. Each has to be available when the addition starts. After the addition
reads them, both are dead. If the machine reads before it writes, `v2` can reuse either register
in that same instruction.

Linear scan represents each value by an interval. A single span can cover more instructions
than necessary when paths diverge. Making it too long can cost a spill. Making it too short
can silently change the answer.

One way to make it too short is to overlook a loop. If a value defined before a loop is read
at the top of each iteration, its register must survive the bottom of the loop too.
