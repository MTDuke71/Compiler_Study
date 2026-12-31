# Compiler Study Glossary

**Purpose:** Reference guide for acronyms, terminology, and concepts used throughout this compiler study project.

## Links
- Up: [[README]]
- Related: [[00-index/invariants]] [[00-index/compiler-map]]

---

## Three-Letter Acronyms (TLAs)

### ADT — Algebraic Data Type
A type built by composing two operations:
- **Sum** (variant): a value is *one of* several alternatives (Rust `enum`, ML `variant`)
- **Product** (record): a value has *all of* several fields (`struct`, tuple)
- "Algebraic" because value counts follow real algebra: product multiplies, sum adds
- Consumed via **pattern matching**, which the typechecker can prove exhaustive
- Native shape of every compiler IR: AST, tokens, TAC, SSA, target instructions
- Solves the **Expression Problem** without needing the Visitor pattern
- **Note:** In older CS literature, ADT means *Abstract Data Type* (a type defined by its operations — Stack, Queue). Modern FP/Rust usage means Algebraic.
- Example: `Expr` enum in [[../lox-rs/src/ast.rs]] is a sum of products
- See: [[zettel/Z0024-sum-types-and-expression-problem]] [[03-parsing/README]] [[05-ir/README]]

### AST — Abstract Syntax Tree
A tree representation of source code structure where:
- Each node represents a language construct (expression, statement, declaration)
- Leaves are terminals (literals, identifiers)
- Internal nodes are operators/control structures
- See: [[01-foundations/day-02-from-text-to-structure]]

### CFG — Control Flow Graph
A directed graph showing:
- Nodes = basic blocks (sequences of instructions)
- Edges = possible control flow between blocks
- Entry/exit points clearly marked
- Essential for optimization analysis
- See: [[05-ir/cfg]]

### CSE — Common Subexpression Elimination
An optimization that:
- Identifies duplicate computations
- Computes them once and reuses the result
- Example: `a*b + a*b` → `temp = a*b; temp + temp`
- See: [[06-optimization/README]]

### DAG — Directed Acyclic Graph
A graph with:
- Directed edges (one-way arrows)
- No cycles (can't return to a node following edges)
- Used in dependency analysis and expression optimization

### DCE — Dead Code Elimination
An optimization that removes:
- Unreachable code (never executed)
- Code whose results are never used
- Variables that are written but never read
- See: [[06-optimization/dead-code]]

### DFA — Deterministic Finite Automaton
A state machine where:
- For each state and input, there's exactly one next state
- Used to recognize tokens in lexical analysis
- More efficient than NFAs for execution
- See: [[02-lexing/regular-languages]]

### GVN — Global Value Numbering
An optimization technique that:
- Assigns numbers to expressions based on computed values
- Identifies equivalent expressions across basic blocks
- More powerful than local CSE

### LVN — Local Value Numbering
Like GVN but:
- Only within a single basic block
- Simpler to implement
- Less powerful but faster

### NFA — Nondeterministic Finite Automaton
A state machine where:
- Multiple next states possible for same input
- Can have epsilon transitions (no input consumed)
- Easier to construct from regex than DFA
- See: [[02-lexing/regular-languages]]

### SSA — Static Single Assignment
An IR property where:
- Each variable is assigned exactly once in the code
- Use phi-functions at merge points
- Makes data flow analysis simpler
- See: [[05-ir/ssa-intuition]]

### TAC — Three-Address Code
An IR format where:
- Each instruction has at most 3 addresses (result, operand1, operand2)
- Example: `t1 = a + b` instead of nested expressions
- Linear representation, easier to optimize than trees
- See: [[05-ir/three-address-code]] [[07-codegen/expressions-to-riscv]]

---

## Formal Language Concepts

### Chomsky Hierarchy
A classification of formal grammars ordered by expressive power:

**Type 3 (Regular):** Recognized by finite automata; no memory; used for lexical analysis (tokens, identifiers)

**Type 2 (Context-Free):** Recognized by pushdown automata; one stack; used for parsing (nested structures, expressions)

**Type 1 (Context-Sensitive):** Recognized by linear-bounded automata; context-dependent rules; used for semantic constraints

**Type 0 (Unrestricted):** Recognized by Turing machines; parsing is undecidable; impractical for compilers

**Key insight:** Each compiler phase uses exactly the minimum level needed—lexing uses Type 3, parsing uses Type 2, semantics needs Type 1.

**Fundamental limitation:** Finite automata (Type 3) cannot recognize balanced parentheses (need arbitrary counting). This is mathematical, not a limitation of implementation.

See detailed analysis: [[zettel/Z0007-chomsky-hierarchy]]

---

## Parsing Algorithms

### LL — Left-to-right, Leftmost derivation
- Top-down parsing
- Predicts production based on lookahead
- LL(k) = k tokens of lookahead
- Easier to implement by hand
- See: [[03-parsing/recursive-descent]]

### LR — Left-to-right, Rightmost derivation
- Bottom-up parsing
- Shift-reduce algorithm
- More powerful than LL
- Usually generated by tools

### LALR — Look-Ahead LR
- Optimized version of LR
- Used by tools like Yacc/Bison
- Good balance of power and efficiency

### PEG — Parsing Expression Grammar
- Alternative to context-free grammars
- Ordered choice (first match wins, no ambiguity)
- Unlimited lookahead with backtracking
- Can recognize some non-context-free languages
- Packrat parsing provides linear time guarantee
- Sometimes combines lexing and parsing (scanner-less)
- Examples: PEG.js, Pest, Python's new parser
- See: [[03-parsing/README]]

### SLR — Simple LR
- Simplified LR parsing
- Less powerful than LALR
- Easier to understand conceptually

---

## Compiler Phases

### Lexing (Lexical Analysis)
- Input: Character stream
- Output: Token stream
- Recognizes words, numbers, operators
- See: [[02-lexing/README]]

### Parsing (Syntax Analysis)
- Input: Token stream
- Output: AST
- Verifies grammatical structure
- See: [[03-parsing/README]]

### Semantic Analysis
- Input: AST
- Output: Annotated AST + symbol table
- Type checking, scope resolution
- See: [[04-semantics/README]]

### IR Generation
- Input: Annotated AST
- Output: Intermediate Representation
- Platform-independent code form
- See: [[05-ir/README]]

### Optimization
- Input: IR
- Output: Optimized IR
- Improves performance, reduces size
- See: [[06-optimization/README]]

### Code Generation
- Input: Optimized IR
- Output: Target code (assembly/machine code)
- Register allocation, instruction selection
- See: [[07-codegen/README]]

---

## Key Concepts

### Basic Block
A sequence of instructions with:
- One entry point (at beginning)
- One exit point (at end)
- No branches in middle
- Fundamental unit in CFG
- See: [[05-ir/cfg]]

### Dominance
In a CFG, node A **dominates** node B if:
- Every path from entry to B passes through A
- Critical for SSA construction
- See: [[05-ir/ssa-intuition]]

### First Set
In parsing, First(α) is:
- The set of terminals that can begin strings derived from α
- Used in LL parser construction
- See: [[03-parsing/README]]

### Follow Set
In parsing, Follow(A) is:
- The set of terminals that can appear immediately after nonterminal A
- Used in LL parser construction
- See: [[03-parsing/README]]

### Graph Coloring
A register allocation algorithm:
- Model registers as colors, variables as graph nodes
- Connect nodes if variables are live at same time (interference)
- Goal: Color graph with K colors (K = number of registers)
- Nodes that "interfere" must have different colors (registers)
- More complex than linear scan but produces better code
- Used in GCC, LLVM for optimized builds
- See: [[07-codegen/registers-are-scarce]]

### Invariant
A property that must remain true:
- Throughout a transformation
- Across all valid states
- Contracts between compiler phases
- See: [[00-index/invariants]] [[zettel/Z0004-invariants]]

### Left Recursion
A grammar rule where:
- A nonterminal can derive itself as leftmost symbol
- Example: `E → E + T`
- Must be eliminated for LL parsing
- See: [[03-parsing/README]]

### Linear Scan Allocation
Visit live intervals in order of their starting points. Reuse a register when its previous value
is finished. If every eligible register is busy, spill a value to memory.
See [[07-codegen/registers-are-scarce]].

### Live Interval
The span from a value's definition to its last required use in an ordering of instructions.
A single interval can include gaps where the value is dead. See [[zettel/Z0025-live-intervals]].

### Phi Function
In SSA form:
- Special function at CFG merge points
- Selects value based on incoming edge
- Example: `x = φ(x₁, x₂)` means x comes from x₁ or x₂
- Not a real machine instruction: it becomes copies before code generation
- See: [[05-ir/ssa-intuition]]

### Register Pressure
How many values need registers at a given point. A call can reduce the number of eligible
registers even when the number of live values stays the same. See [[07-codegen/calling-conventions]].

### Register Spilling
When there aren't enough registers:
- Store values to memory (stack)
- Load them back when needed
- Performance cost
- See: [[07-codegen/registers-are-scarce]]

### Symbol Table
A data structure tracking:
- Variable names and their properties
- Scope information
- Type information
- Declaration locations
- See: [[04-semantics/symbol-tables]] [[04-semantics/resolver]]

### Token
The output unit of lexical analysis:
- Type (identifier, number, operator, keyword)
- Value (lexeme)
- Position (line, column)
- See: [[02-lexing/tokens-vs-characters]]

---

## Common Terminology

### Back Edge
An arrow in the CFG that leads to an earlier block. It is what makes a loop.
- See: [[05-ir/cfg]]

### Backpatching
Filling in the target of a jump later, once the code it jumps to exists:
- Needed because an `if` or a loop jumps to code that hasn't been generated yet
- See: [[07-codegen/variables-and-control-flow]]

### Activation Record (Stack Frame)
Everything one running call needs: arguments, locals, and how to get back to the caller
- **Control link**: points to the caller's record (who called me)
- **Access link**: points to the enclosing scope's record (where my names are looked up)
- See: [[Stanford/lecture-60-activation-records]] [[04-semantics/functions-and-return]] [[07-codegen/functions-and-stack-frames]]

### Arity
The number of arguments a function expects:
- `clock()` has arity 0, `fun add(a, b)` has arity 2
- Lox checks it at runtime, on every call
- See: [[04-semantics/callables-and-native-functions]]

### Associativity
Whether operators group left-to-right or right-to-left:
- **Left**: `a - b - c` = `(a - b) - c`
- **Right**: `a = b = c` = `a = (b = c)`
- See: [[03-parsing/precedence-and-associativity]]

### Bump Allocator
The simplest way to hand out memory: keep one pointer, and move it along by the size of each request.
- Allocating takes a few instructions. Freeing a single object is impossible
- See: [[07-codegen/strings-and-the-heap]]

### Calling Convention
The agreement about which registers and stack slots carry arguments, results and return addresses:
- Lets code from different compilers call each other
- **Caller-saved** registers may be destroyed by a call, **callee-saved** ones may not
- See: [[07-codegen/calling-conventions]]

### Closure
A function together with the scope it was declared in:
- Captures variables, not their values, so later changes are visible
- Keeps its scope alive after the block or call that created it has ended
- See: [[04-semantics/closures]]

### Differential Testing
Running the same input through two implementations and comparing the results:
- Example: a Lox program run by the interpreter and by the compiled binary
- Finds wrong answers without anyone writing down the right ones
- See: [[07-codegen/expressions-to-riscv]]

### Fast Path / Slow Path
Handling the common case with a few inline instructions, and jumping elsewhere for everything else:
- Example: Lox's `+` adds two numbers directly, and calls the runtime for strings and errors
- See: [[07-codegen/strings-and-the-heap]]

### First-Class Value
A value with no special restrictions:
- Can be stored in a variable, passed as an argument, and returned from a call
- Lox functions are first-class, so the callee in `f()` can be any expression
- See: [[04-semantics/callables-and-native-functions]]

### Garbage
Memory that the program can no longer reach, but that hasn't been freed:
- Example: every earlier `s` in a loop of `s = s + "x"`
- A **garbage collector** finds it and makes it usable again
- See: [[07-codegen/strings-and-the-heap]] [[Stanford/lecture-87-automatic-memory-management]]

### Linker Relaxation
The linker replacing instructions with shorter ones once it knows the final addresses:
- On RISC-V it can reach global variables through the register `gp`
- See: [[07-codegen/variables-and-control-flow]]

### Lowering
Translating a program from one representation to another that is closer to the machine:
- Example: turning the tree into three-address code
- See: [[07-codegen/expressions-to-riscv]]

### NaN Boxing
Storing any value of a dynamically typed language in the 64 bits of a double:
- Numbers are ordinary doubles
- Everything else uses "not a number" bit patterns that arithmetic never produces
- A string is such a pattern with its address inside
- See: [[07-codegen/expressions-to-riscv]]

### Native Function
A function callable from the source language but implemented in the host language:
- Example: Lox's `clock()`, written in Rust
- Gives programs access to things the language cannot express itself, such as the system clock
- See: [[04-semantics/callables-and-native-functions]]

### Precedence
Operator priority in parsing:
- Higher precedence binds tighter
- Example: `*` before `+` means `2 + 3 * 4` = `2 + (3 * 4)`
- See: [[03-parsing/precedence-and-associativity]]

### Lexeme
The actual text matched by a token:
- Token type: IDENTIFIER
- Lexeme: "count"
- See: [[02-lexing/tokens-vs-characters]]

### Liveness
A variable is **live** at a point if:
- Its value may be used later
- It hasn't been overwritten
- Critical for register allocation
- See: [[06-optimization/data-flow]]

### Reaching Definition
A definition (assignment) **reaches** a point if:
- The value might be used there
- It hasn't been overwritten on some path
- Used in data flow analysis
- See: [[06-optimization/data-flow]]

### Scope
The region where a name binding is valid:
- Lexical scope: Determined by source code structure
- Dynamic scope: Determined by runtime call stack
- See: [[04-semantics/scope]] [[04-semantics/functions-and-return]]

### Resolver
A pass that matches each use of a name to one variable, before the program runs:
- Records how many scopes outward each local variable lives
- Also reports mistakes that depend only on scopes, such as a top-level `return`
- See: [[04-semantics/resolver]]

### Static Analysis
Learning about a program without running it:
- Visits every path once, including ones that would never be taken
- Examples: the resolver, type checking, data flow analysis
- See: [[04-semantics/resolver]] [[06-optimization/data-flow]]

### Terminator
The last line of a basic block, which says where to go next:
- In `lox-rs`: `jump`, `branch` or `return`
- See: [[05-ir/cfg]]

### Unreachable Code
Code that no path through the program leads to, such as anything after a `return`:
- Found by following every arrow from the first block. What isn't reached can be dropped
- See: [[07-codegen/functions-and-stack-frames]]

### Unwinding
Leaving several nested constructs at once, cleaning up each one on the way out:
- Used for runtime errors, exceptions, and `return` in a tree-walking interpreter
- In Rust, `?` unwinds one level at a time
- See: [[04-semantics/functions-and-return]]

### Use-Def Chain
A data structure linking:
- Each **use** of a variable
- To its possible **definitions**
- Essential for optimization

### Def-Use Chain
The reverse of use-def:
- Each **definition** of a variable
- To all its possible **uses**

### Virtual Register
A name for one intermediate result in the IR:
- There is no limit on how many a program uses
- Register allocation later maps them to real registers or stack slots
- See: [[07-codegen/expressions-to-riscv]] [[07-codegen/registers-are-scarce]]

---

## State & Representation

### State
The configuration of a system at a point in execution:
- Variable values
- Control location
- Memory contents
- See: [[zettel/Z0001-state]] [[01-foundations/language-as-state]]

### Representation
How information is encoded:
- Concrete syntax (source code text)
- Abstract syntax (AST)
- Intermediate forms (IR)
- Machine code
- See: [[zettel/Z0003-representation]]

---

## Additional Notes

### Acronyms to Remember
- **IR** = Intermediate Representation (general term)
- **IC** = Intermediate Code (similar to IR)
- **RTL** = Register Transfer Language (some compilers' IR)
- **GIMPLE** = GCC's high-level IR
- **LLVM IR** = LLVM's intermediate representation

### Common Abbreviations
- **opt** = optimization
- **expr** = expression
- **stmt** = statement
- **decl** = declaration
- **def** = definition
- **temp** = temporary variable

---

## Related Documents
- [[00-index/invariants]] - Properties that must be preserved
- [[00-index/compiler-map]] - Visual overview of compiler structure
- [[00-index/curriculum-roadmap]] - Learning progression
- [[README]] - Project overview
