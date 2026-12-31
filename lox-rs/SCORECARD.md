# Scorecard

## Links
- Up: [[README]]
- Related: [[lox-rs/COMPILER]] [[lox-rs/STUDY-PLAN]] [[00-index/learning-log]]

How many of the 247 programs in `loxcraft/examples` give the right result?

| Date | Step | Commit | Interpreter | Compiler | What changed |
|---|---|---|---|---|---|
| 2026-03-27 | First version | `686fb0f` | 109 | | Expressions, variables, `if`, loops |
| 2026-04-03 | Block scoping fix | `e072818` | 111 | | +2. Five programs that used to loop forever now stop |
| 2026-12-22 | 1A: callables, `clock()` | `c015869` | 115 | | +4: calling something that isn't a function |
| 2026-12-23 | 1B: functions, `return` | `2584a33` | 134 | | +19 |
| 2026-12-26 | 1C: closures | `efbbb36` | 147 | | +16, −3 |
| 2026-12-28 | 2A, 2B: resolver | `58866b9` | 155 | | +8, including the 3 lost in 1C |
| 2026-12-28 | Compiler 1: expressions, `print` | `7fdcb9c` | 155 | 58 | 18 compiled and run, 40 correctly rejected |
| 2026-12-29 | Compiler 2: variables, `if`, loops, `and`/`or` | `b6f6693` | 155 | 63 | +5. Most of the rest need strings or functions |
| 2026-12-30 | Compiler 3: strings | `023fb84` | 155 | 115 | +52. The other 40 that the interpreter passes all need functions |
| 2026-12-30 | Compiler 4: functions, `return`, `clock()` | `0c1176f` | 155 | 138 | +23. The other 18 that the interpreter passes need closures. One passes only when compiled: the stack overflow |
| 2026-12-31 | Compiler 5, [[07-codegen/registers-are-scarce]] | | 155 | 138 | Same programs pass. The generated code uses fewer stack slots |

## What the History Shows

**Closures broke three programs that used to pass.** Two of them, `closure/assign_to_shadowed_later.lox` and
`variable/early_bound.lox`, are the `showA` problem from [[04-semantics/closures]]. In 1B they passed by luck:
a function could only see global variables, and the global happened to be the right one. The resolver made
them pass for the right reason.

**What the interpreter still misses:** 86 programs need classes or property access. Of the other 6, four test
size limits that `lox-rs` doesn't have, one expects different wording, and one is the crash on very deep
recursion.

## Keeping It Up to Date

1. When a step is finished, add a row with the scores that `cargo test` prints.
2. Leave the commit empty, because a commit can't contain its own ID. Fill it in with the next step.

`tests/loxcraft_results.txt` says which programs pass. Git keeps every version of it, so this shows what a
step gained:

```powershell
git show COMMIT -- tests/loxcraft_results.txt
```

The rows before Compiler 1 were filled in later, by building each old commit and scoring it with the rules in
`tests/loxcraft.rs`. For 1A, four programs were taken off by hand, because they failed as expected but for the
wrong reason: functions didn't exist yet.
