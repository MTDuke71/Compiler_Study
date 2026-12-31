# Lox Language Specification

## Links
- Up: [[lox-rs/STUDY-PLAN]]
- Source: *Crafting Interpreters* by Robert Nystrom (Ch 3, 4, 7-13, Appendix I)
- Related: [[00-index/invariants]] [[lox-rs/COMPILER]] [[lox-rs/SCORECARD]]

## Purpose

A numbered specification extracted from *Crafting Interpreters* for **traceability** between spec items and the lox-rs implementation. Each item has a unique ID that maps to source code and tests.

There are two implementations: the **interpreter**, and the **compiler** to RISC-V ([[lox-rs/COMPILER]]). They share the scanner, parser and resolver.

---

## Where We Stand

*As of 2026-12-30, after Compiler 4 (`0c1176f`).*

| Category | Rules | Interpreter | Compiler |
|----------|-------|-------------|----------|
| LOX-LEX (Lexical) | 17 | 17 | 17 |
| LOX-SYN (Syntax) | 33 | 27 | 27 |
| LOX-SEM (Semantic) | 97 | 71 | 68 |
| LOX-ERR (Errors) | 30 | 20 | 21 |
| **Total** | **177** | **135** | **133** |

LOX-SYN-002 counts as done, although it lacks class declarations.

**What is missing:**

| | Interpreter | Compiler |
|---|---|---|
| Classes and inheritance, 40 rules | Not yet | Not yet |
| Closures: LOX-SEM-088, 089, 090 | Done | Rejected with a message |
| Stack overflow: LOX-ERR-042 | Crashes without a proper error | Done |
| Freeing memory: LOX-SEM-150 | Partly, so not counted | Never frees anything |

**Every rule marked ✅ has a test.** Two kinds of mistakes are easy to miss, so they have tests of their own:

- **In the scanner or the parser:** `tests/compiled/` checks that the interpreter and the compiler agree. They
  share this code, so they would both be wrong in the same way. The unit tests know the right answer.
- **In the messages:** loxcraft only checks *that* a program is rejected. `tests/syntax_errors.rs` checks what is
  printed, and that one mistake doesn't hide the next.

---

## Traceability Key

| Column | Meaning |
|--------|---------|
| **ID** | Unique spec identifier |
| **Rule** | What the language must do |
| **Status** | For the parts that both implementations share: is it done? |
| **Interpreter**, **Compiler** | Is it done, and where? |
| **Code** | `file::function`. `runtime` is `runtime/runtime.rs`, the others are in `src/` |
| **Tests** | One to three tests that cover the rule, not all of them |

| Mark | Meaning |
|------|---------|
| ✅ | Works. Checked for every rule on 2026-12-30, by running a small program with a known result |
| 🔶 | Partly done |
| ⬜ | Not yet |
| ❌ | Not supported. The remark says what happens instead |

| Test name | Where it is |
|-----------|-------------|
| `some_name` | A unit test, next to the code. Knows the right answer |
| `syntax_errors::some_name` | `tests/syntax_errors.rs`. Knows the exact messages |
| `loxcraft/...` | `loxcraft/examples/`, run by `tests/loxcraft.rs`. Knows the right output, but for errors only the kind: before or while running |
| `compiled/...` | `tests/compiled/`. Checks that both implementations agree |

---

## LOX-LEX: Lexical Rules

*Source: CI Chapter 4 (Scanning), Appendix I (Lexical Grammar)*

| ID | Rule | Status | Code | Tests |
|---|---|---|---|---|
| LOX-LEX-001 | Single-character tokens: `(` `)` `{` `}` `,` `.` `-` `+` `;` `*` | ✅ | `scanner::scan_token` | `single_char_tokens` |
| LOX-LEX-002 | One-or-two-character tokens: `!` `!=` `=` `==` `<` `<=` `>` `>=` | ✅ | `scanner::scan_token` | `two_char_tokens`, `single_without_second_char` |
| LOX-LEX-003 | Slash `/` is a token; `//` begins a comment to end of line | ✅ | `scanner::scan_token` | `comment_is_skipped`, `loxcraft/comments/line_at_eof` |
| LOX-LEX-004 | Whitespace (space, `\r`, `\t`) is ignored; newlines increment line counter | ✅ | `scanner::scan_token` | `whitespace_is_skipped`, `multiline_tracks_line_number` |
| LOX-LEX-005 | String literals are delimited by double quotes `"..."` | ✅ | `scanner::string` | `string_literal_value` |
| LOX-LEX-006 | Strings may span multiple lines; newlines inside strings increment line counter | ✅ | `scanner::string` | `loxcraft/string/multiline`, `lines_inside_a_string_are_counted` |
| LOX-LEX-007 | No escape sequences are processed in strings | ✅ | `scanner::string` | `string_has_no_escapes` |
| LOX-LEX-008 | Unterminated string is a scan error | ✅ | `scanner::string` | `unterminated_string_sets_error` |
| LOX-LEX-009 | Number literals: one or more digits, optional `.` followed by one or more digits | ✅ | `scanner::number` | `number_integer`, `number_float` |
| LOX-LEX-010 | Leading dot (`.5`) and trailing dot (`5.`) are not valid number literals | ✅ | `scanner::number` | `loxcraft/number/leading_dot`, `loxcraft/number/trailing_dot` |
| LOX-LEX-011 | Numbers are stored as double-precision floating point | ✅ | `scanner::number` | `number_float`, `loxcraft/number/literals` |
| LOX-LEX-012 | Identifiers start with an ASCII letter or `_`, followed by ASCII letters, digits, or `_` | ✅ | `scanner::identifier` | `loxcraft/function/parameters`, `loxcraft/closure/assign_to_closure` |
| LOX-LEX-013 | Reserved keywords: `and`, `class`, `else`, `false`, `for`, `fun`, `if`, `nil`, `or`, `print`, `return`, `super`, `this`, `true`, `var`, `while` | ✅ | `scanner::keyword` | `keywords_recognised` |
| LOX-LEX-014 | Keywords are recognized by lookup after scanning an identifier | ✅ | `scanner::identifier` | `keyword_prefix_is_identifier` |
| LOX-LEX-015 | Maximal munch: the longest matching lexeme wins | ✅ | `scanner::match_char` | `two_char_tokens`, `keyword_prefix_is_identifier` |
| LOX-LEX-016 | Unexpected characters produce an error but scanning continues | ✅ | `scanner::scan_token` | `unexpected_char_sets_error`, `scanning_goes_on_after_an_unexpected_char` |
| LOX-LEX-017 | Scanner errors set a `had_error` flag; multiple errors may be reported | ✅ | `scanner::error` | `unexpected_char_sets_error`, `syntax_errors::scanner_reports_every_error` |

---

## LOX-SYN: Syntax Rules

*Source: CI Chapters 5-6, 8, Appendix I (Syntax Grammar)*

### Declarations

| ID | Rule | Status | Code | Tests |
|---|---|---|---|---|
| LOX-SYN-001 | A program is a sequence of declarations followed by EOF | ✅ | `parser::parse` | `loxcraft/empty_file` |
| LOX-SYN-002 | A declaration is a class declaration, function declaration, variable declaration, or statement | 🔶 | `parser::declaration` | `function_declaration`, `var_with_initializer`. **Classes: not yet** |
| LOX-SYN-003 | Variable declaration: `var` IDENTIFIER (`=` expression)? `;` | ✅ | `parser::var_declaration` | `var_with_initializer`, `var_without_initializer` |
| LOX-SYN-004 | Function declaration: `fun` IDENTIFIER `(` parameters? `)` `{` body `}` | ✅ | `parser::function` | `function_declaration` |
| LOX-SYN-005 | Class declaration: `class` IDENTIFIER (`<` IDENTIFIER)? `{` methods `}` | ⬜ | | |
| LOX-SYN-006 | Methods are function declarations without the `fun` keyword | ⬜ | | |

### Statements

| ID | Rule | Status | Code | Tests |
|---|---|---|---|---|
| LOX-SYN-010 | Expression statement: expression `;` | ✅ | `parser::expression_statement` | `number_expression_statement` |
| LOX-SYN-011 | Print statement: `print` expression `;` | ✅ | `parser::print_statement` | `print_statement_parses` |
| LOX-SYN-012 | Block: `{` declarations* `}` | ✅ | `parser::block` | `loxcraft/block/empty`, `loxcraft/block/scope` |
| LOX-SYN-013 | If statement: `if` `(` expression `)` statement (`else` statement)? | ✅ | `parser::if_statement` | `if_without_else`, `if_with_else` |
| LOX-SYN-014 | While statement: `while` `(` expression `)` statement | ✅ | `parser::while_statement` | `while_statement_parses` |
| LOX-SYN-015 | For statement: `for` `(` (varDecl \| exprStmt \| `;`) expression? `;` expression? `)` statement | ✅ | `parser::for_statement` | `loxcraft/for/syntax`, `loxcraft/for/statement_condition`, `loxcraft/for/statement_increment` |
| LOX-SYN-016 | Return statement: `return` expression? `;` | ✅ | `parser::return_statement` | `call_returns_a_value`, `bare_return_returns_nil_and_stops` |

### Expressions (by precedence, lowest to highest)

| ID | Rule | Status | Code | Tests |
|---|---|---|---|---|
| LOX-SYN-020 | Assignment: IDENTIFIER `=` assignment (right-associative) | ✅ | `parser::assignment` | `loxcraft/assignment/associativity` |
| LOX-SYN-021 | Logical or: `or` (left-associative) | ✅ | `parser::or` | `logical_or`, `loxcraft/logical_operator/or` |
| LOX-SYN-022 | Logical and: `and` (left-associative) | ✅ | `parser::and` | `logical_and`, `loxcraft/logical_operator/and` |
| LOX-SYN-023 | Equality: `==` `!=` (left-associative) | ✅ | `parser::equality` | `loxcraft/precedence`, `operators_group_from_the_left` |
| LOX-SYN-024 | Comparison: `<` `<=` `>` `>=` (left-associative) | ✅ | `parser::comparison` | `loxcraft/precedence`, `loxcraft/operator/comparison` |
| LOX-SYN-025 | Addition/subtraction: `+` `-` (left-associative) | ✅ | `parser::term` | `arithmetic_precedence`, `loxcraft/precedence`, `operators_group_from_the_left` |
| LOX-SYN-026 | Multiplication/division: `*` `/` (left-associative) | ✅ | `parser::factor` | `arithmetic_precedence`, `loxcraft/precedence`, `operators_group_from_the_left` |
| LOX-SYN-027 | Unary: `!` `-` (right-associative, prefix) | ✅ | `parser::unary` | `loxcraft/operator/negate`, `loxcraft/operator/not` |
| LOX-SYN-028 | Call: expression `(` arguments? `)` — may chain | ✅ | `parser::call` | `loxcraft/function/nested_call_with_arguments` |
| LOX-SYN-029 | Property access: expression `.` IDENTIFIER | ⬜ | | |
| LOX-SYN-030 | Property set: expression `.` IDENTIFIER `=` expression | ⬜ | | |
| LOX-SYN-031 | `super` `.` IDENTIFIER | ⬜ | | |
| LOX-SYN-032 | `this` | ⬜ | | |
| LOX-SYN-033 | Primary: NUMBER, STRING, `true`, `false`, `nil`, IDENTIFIER, `(` expression `)` | ✅ | `parser::primary` | `loxcraft/expressions/parse`, `number_literal`, `string_literal`, `bool_literal`, `nil_literal` |
| LOX-SYN-034 | Maximum 255 arguments in a call expression | ✅ | `parser::finish_call` | `loxcraft/function/too_many_arguments` |
| LOX-SYN-035 | Maximum 255 parameters in a function declaration | ✅ | `parser::function` | `loxcraft/function/too_many_parameters` |

### Error Recovery

| ID | Rule | Status | Code | Tests |
|---|---|---|---|---|
| LOX-SYN-040 | On parse error, synchronize by discarding tokens to the next statement boundary | ✅ | `parser::synchronize` | `syntax_errors::parser_reports_every_error`, `syntax_errors::parser_skips_the_rest_of_a_bad_statement` |
| LOX-SYN-041 | Statement boundaries: `;` or keywords `class`, `fun`, `var`, `for`, `if`, `while`, `print`, `return` | ✅ | `parser::synchronize` | `syntax_errors::parser_starts_again_after_a_semicolon`, `syntax_errors::parser_starts_again_at_a_statement_keyword` |
| LOX-SYN-042 | Dangling else: `else` binds to the nearest preceding `if` | ✅ | `parser::if_statement` | `loxcraft/if/dangling_else` |
| LOX-SYN-043 | For loop desugars to a while loop (not a distinct AST node) | ✅ | `parser::for_statement` | `for_without_clauses_desugars_to_while`, `for_with_initializer_desugars_to_block_containing_while` |

---

## LOX-SEM: Semantic Rules

*Source: CI Chapters 3, 7-13*

### Types and Values

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-001 | The basic value types are numbers, strings, booleans and `nil`. Functions, classes and instances are values too | ✅ `token::Literal` | ✅ `nanbox.rs` | `number_literal`, `string_literal`, `bool_literal`, `nil_literal` |
| LOX-SEM-002 | Numbers are double-precision IEEE 754 floating point | ✅ `token::Literal` | ✅ `nanbox.rs` | `loxcraft/number/literals`, `loxcraft/number/nan_equality`, `compiled/number_formats` |
| LOX-SEM-003 | Strings are sequences of characters (no escape processing) | ✅ `token::Literal` | ✅ `nanbox.rs` | `loxcraft/string/literals`, `compiled/string_characters` |
| LOX-SEM-004 | Booleans are `true` or `false` | ✅ `token::Literal` | ✅ `nanbox.rs` | `bool_literal` |
| LOX-SEM-005 | `nil` represents the absence of a value | ✅ `token::Literal` | ✅ `nanbox.rs` | `nil_literal` |
| LOX-SEM-006 | Dynamic typing: a variable can hold a value of any type, and the type can change. Using a wrong type is only an error when that code runs | ✅ `token::Literal` | ✅ `nanbox.rs` | `a_variable_can_change_its_type`, `compiled/changing_types` |

### Truthiness

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-010 | `false` is falsy | ✅ `interpreter::is_truthy` | ✅ `codegen::is_falsey` | `loxcraft/if/truth`, `compiled/truthiness` |
| LOX-SEM-011 | `nil` is falsy | ✅ `interpreter::is_truthy` | ✅ `codegen::is_falsey` | `bang_nil_is_true`, `loxcraft/if/truth` |
| LOX-SEM-012 | All other values are truthy (numbers including 0, non-empty and empty strings) | ✅ `interpreter::is_truthy` | ✅ `codegen::is_falsey` | `bang_number_is_false`, `loxcraft/if/truth`, `compiled/string_truthiness` |

### Equality

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-015 | `nil == nil` is `true` | ✅ `token::eq` | ✅ `runtime::lox_equal` | `nil_equals_nil` |
| LOX-SEM-016 | `nil == (anything else)` is `false` | ✅ `token::eq` | ✅ `runtime::lox_equal` | `loxcraft/operator/equals`, `compiled/equality` |
| LOX-SEM-017 | Values of different types are never equal (e.g. `1 == "1"` is `false`) | ✅ `token::eq` | ✅ `runtime::lox_equal` | `loxcraft/operator/equals`, `loxcraft/bool/equality` |
| LOX-SEM-018 | Values of the same type use value equality (numbers by value, strings by contents) | ✅ `token::eq` | ✅ `runtime::lox_equal` | `loxcraft/operator/equals`, `compiled/string_equality` |
| LOX-SEM-019 | `!=` is the logical negation of `==` | ✅ `interpreter::evaluate` | ✅ `codegen::instr` | `inequality`, `loxcraft/operator/not_equals` |
| LOX-SEM-020 | Equality never produces a runtime error regardless of operand types | ✅ `token::eq` | ✅ `runtime::lox_equal` | `loxcraft/bool/equality` |
| LOX-SEM-021 | A function is only equal to itself, and each time a `fun` declaration runs it makes a new one | ✅ `token::eq` | ✅ `runtime::lox_equal` | `callables_compare_by_identity`, `compiled/function_values` |

### Arithmetic Operators

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-025 | Binary `-`, `*`, `/`: both operands must be numbers; result is a number | ✅ `interpreter::number_op` | ✅ `codegen::arithmetic` | `subtraction`, `division`, `loxcraft/operator/multiply`, `loxcraft/operator/subtract_num_nonnum` |
| LOX-SEM-026 | Binary `+` with two numbers: numeric addition, result is a number | ✅ `interpreter::evaluate` | ✅ `codegen::instr` | `arithmetic_precedence`, `loxcraft/operator/add` |
| LOX-SEM-027 | Binary `+` with two strings: concatenation, result is a string | ✅ `interpreter::evaluate` | ✅ `runtime::lox_concat` | `string_concatenation`, `compiled/strings` |
| LOX-SEM-028 | Binary `+` with any other type combination: runtime error | ✅ `interpreter::evaluate` | ✅ `runtime::lox_concat` | `number_plus_string_is_error`, `loxcraft/operator/add_num_nil` |
| LOX-SEM-029 | Unary `-`: operand must be a number; result is its negation | ✅ `interpreter::evaluate` | ✅ `codegen::instr` | `unary_negate`, `loxcraft/operator/negate_nonnum` |
| LOX-SEM-030 | Unary `!`: operand may be any type; result is `!isTruthy(operand)` (always a boolean) | ✅ `interpreter::evaluate` | ✅ `codegen::instr` | `bang_true_is_false`, `bang_nil_is_true` |
| LOX-SEM-031 | Binary operands are evaluated left-to-right | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `compiled/error_order` |

### Comparison Operators

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-035 | `<`, `<=`, `>`, `>=`: both operands must be numbers | ✅ `interpreter::number_op` | ✅ `codegen::comparison` | `loxcraft/operator/comparison`, `loxcraft/operator/less_nonnum_num` |
| LOX-SEM-036 | Comparison result is a boolean | ✅ `interpreter::number_op` | ✅ `codegen::comparison` | `comparison_greater`, `comparison_less_equal` |

### Logical Operators

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-040 | `and` evaluates left operand; if falsy, returns it without evaluating right | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `logical_and_returns_left_on_falsy`, `loxcraft/logical_operator/and` |
| LOX-SEM-041 | `and` evaluates right operand if left is truthy; returns right operand's value | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `loxcraft/logical_operator/and`, `loxcraft/logical_operator/and_truth` |
| LOX-SEM-042 | `or` evaluates left operand; if truthy, returns it without evaluating right | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `logical_or_short_circuits_on_truthy`, `loxcraft/logical_operator/or` |
| LOX-SEM-043 | `or` evaluates right operand if left is falsy; returns right operand's value | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `loxcraft/logical_operator/or`, `loxcraft/logical_operator/or_truth` |
| LOX-SEM-044 | Logical operators return the *actual operand value*, not a boolean coercion | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `loxcraft/logical_operator/and`, `loxcraft/logical_operator/or` |

### Variables

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-050 | `var` with initializer: evaluates initializer, binds result to name in current scope | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `var_with_initializer`, `loxcraft/variable/use_global_in_initializer` |
| LOX-SEM-051 | `var` without initializer: binds name to `nil` in current scope | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `loxcraft/variable/uninitialized` |
| LOX-SEM-052 | A name refers to the variable in the nearest enclosing scope that declared it before this use, or else to a global (see LOX-SEM-141) | ✅ `interpreter::scope_at` | ✅ `lower::variable` | `shadowing_picks_the_nearest_variable` |
| LOX-SEM-053 | Accessing an undefined variable is a runtime error | ✅ `environment::get` | ✅ `codegen::check_defined` | `undefined_variable_is_runtime_error`, `loxcraft/variable/undefined_global` |
| LOX-SEM-054 | Assignment evaluates the value, stores it in the variable's environment; returns the value | ✅ `interpreter::evaluate` | ✅ `lower::expr` | `loxcraft/assignment/syntax`, `loxcraft/assignment/associativity` |
| LOX-SEM-055 | Assigning to an undefined variable is a runtime error (assignment does not create variables) | ✅ `environment::assign` | ✅ `codegen::check_defined` | `loxcraft/assignment/undefined` |
| LOX-SEM-056 | A variable may be redeclared at the same scope level (new binding replaces old) at global scope | ✅ `environment::define` | ✅ `lower::define` | `loxcraft/variable/redefine_global`, `loxcraft/variable/redeclare_global` |

### Scoping

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-060 | Entering a block (`{`) creates a new scope (new environment) chained to the enclosing one | ✅ `interpreter::execute_block` | ✅ `lower::try_stmt` | `loxcraft/block/scope`, `loxcraft/variable/in_nested_block` |
| LOX-SEM-061 | Exiting a block (`}`) discards the block's scope | ✅ `interpreter::execute_block` | ✅ `lower::try_stmt` | `block_scoping_does_not_leak` |
| LOX-SEM-062 | A local variable shadows an outer variable with the same name | ✅ `interpreter::scope_at` | ✅ `lower::variable` | `loxcraft/variable/shadow_global`, `loxcraft/variable/shadow_local` |
| LOX-SEM-063 | The shadowed outer variable is restored when the inner scope exits | ✅ `interpreter::execute_block` | ✅ `lower::try_stmt` | `loxcraft/variable/shadow_local` |

### Print

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-065 | `print` evaluates its expression, converts the result to a string, and outputs to stdout | ✅ `interpreter::execute` | ✅ `runtime::lox_print` | `loxcraft/expressions/evaluate` |
| LOX-SEM-066 | Whole numbers print without `.0`, others with as many digits as needed. In lox-rs, special values print as `inf`, `-inf` and `NaN` | ✅ `token::fmt` | ✅ `runtime::lox_print` | `loxcraft/number/literals`, `compiled/number_formats` |
| LOX-SEM-067 | `nil` prints as `"nil"` | ✅ `token::fmt` | ✅ `runtime::lox_print` | `loxcraft/nil/literal` |
| LOX-SEM-068 | Booleans print as `"true"` or `"false"` | ✅ `token::fmt` | ✅ `runtime::lox_print` | `loxcraft/bool/not` |
| LOX-SEM-069 | A function prints as `<fn name>`, and a native function as `<native fn>` | ✅ `callable::fmt` | ✅ `runtime::function_text` | `native_functions_print_as_native_fn`, `lox_functions_check_arity_and_print_their_name`, `compiled/function_values` |

### Control Flow

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-070 | `if`: condition is evaluated; if truthy, then-branch executes; otherwise else-branch (if present) | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `loxcraft/if/if`, `loxcraft/if/else` |
| LOX-SEM-071 | `while`: condition is evaluated before each iteration; body executes while truthy | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `while_false_never_runs`, `loxcraft/while/syntax` |
| LOX-SEM-072 | `for` initializer executes once; condition tested before each iteration; increment runs after each body | ✅ `parser::for_statement` | ✅ same code | `loxcraft/for/syntax` |
| LOX-SEM-073 | `for` with omitted condition loops forever (condition defaults to `true`) | ✅ `parser::for_statement` | ✅ same code | `loxcraft/for/syntax`, `loxcraft/for/return_inside` |
| LOX-SEM-074 | `for` variable declaration is scoped to the loop | ✅ `parser::for_statement` | ✅ same code | `loxcraft/for/scope` |

### Functions

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-080 | A function declaration creates a function object and binds it to the name in the current scope | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `call_returns_a_value`, `compiled/functions` |
| LOX-SEM-081 | Functions are first-class values: can be stored in variables, passed as arguments, returned. A name without `()` refers to the function and doesn't call it | ✅ `callable::LoxCallable` | ✅ `codegen::call` | `functions_can_be_passed_and_returned`, `compiled/function_values` |
| LOX-SEM-082 | Calling a function: evaluate arguments left-to-right, create new environment with params bound to args | ✅ `callable::call` | ✅ `codegen::call` | `recursion_gives_each_call_its_own_parameters`, `compiled/arguments` |
| LOX-SEM-083 | Wrong number of arguments is a runtime error: "Expected N arguments but got M." | ✅ `interpreter::evaluate` | ✅ `runtime::lox_wrong_argument_count` | `wrong_argument_count_is_an_error`, `compiled/error_too_few` |
| LOX-SEM-084 | Calling a non-callable value is a runtime error: "Can only call functions and classes." | ✅ `interpreter::evaluate` | ✅ `runtime::lox_not_callable` | `calling_a_non_callable_is_an_error`, `compiled/error_call_number` |
| LOX-SEM-085 | `return` with a value: exits the function immediately, returning that value | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `return_escapes_nested_blocks_and_loops`, `compiled/returns` |
| LOX-SEM-086 | `return` without a value: returns `nil` | ✅ `interpreter::execute` | ✅ `lower::try_stmt` | `bare_return_returns_nil_and_stops` |
| LOX-SEM-087 | Reaching the end of a function body without `return`: implicitly returns `nil` | ✅ `callable::call` | ✅ `lower::function` | `falling_off_the_end_returns_nil` |
| LOX-SEM-088 | A function captures the environment at declaration time (closure) | ✅ `callable::LoxFunction` | ❌ rejected | `closure_keeps_its_variable_after_the_function_ends`, `loxcraft/closure/nested_closure` |
| LOX-SEM-089 | When called, the closure environment is the parent of the function's local environment | ✅ `callable::call` | ❌ rejected | `closure_uses_the_declaring_scope_not_the_callers` |
| LOX-SEM-090 | Multiple closures over the same variable share state (mutations visible to each other) | ✅ `environment::Environment` | ❌ rejected | `closures_in_one_scope_share_its_variables`, `loxcraft/closure/assign_to_closure` |
| LOX-SEM-091 | Native function `clock()` takes 0 arguments and returns a number of seconds since a fixed moment. Only the difference between two calls means something. In lox-rs, the moment is the start of 1970 | ✅ `callable::Clock` | ✅ `runtime::clock` | `clock_returns_seconds_since_epoch`, `compiled/clock` |
| LOX-SEM-092 | Order of a call: callee, arguments, "is it callable?", "right number of arguments?". The first problem is the one reported | ✅ `interpreter::evaluate` | ✅ `codegen::call` | `arguments_are_evaluated_before_the_callee_is_checked`, `compiled/error_call_order` |

### Classes

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-100 | A class declaration creates a LoxClass and binds it to the name in the current scope. Classes are first-class values, like functions | ⬜ | ⬜ | |
| LOX-SEM-101 | Calling a class (e.g. `Foo()`) creates a new instance of that class and returns it | ⬜ | ⬜ | |
| LOX-SEM-102 | Properties can be freely added to any instance via set expressions (`obj.field = value`) | ⬜ | ⬜ | |
| LOX-SEM-103 | Getting a property: check instance fields first, then class methods | ⬜ | ⬜ | |
| LOX-SEM-104 | Getting an undefined property (not a field and not a method) is a runtime error | ⬜ | ⬜ | |
| LOX-SEM-105 | Methods are stored on the class, not on individual instances | ⬜ | ⬜ | |
| LOX-SEM-106 | Accessing a method on an instance returns a bound method with `this` set to that instance | ⬜ | ⬜ | |
| LOX-SEM-107 | `this` inside a method refers to the instance the method was accessed on | ⬜ | ⬜ | |
| LOX-SEM-108 | `this` is only valid inside a method body; using it elsewhere is a compile-time error | ⬜ | ⬜ | |
| LOX-SEM-109 | If a class defines `init()`, it is called automatically on instantiation with forwarded arguments | ⬜ | ⬜ | |
| LOX-SEM-110 | `init()` always returns `this`, even with an explicit `return` | ⬜ | ⬜ | |
| LOX-SEM-111 | Returning a non-nil value from `init()` is a compile-time error; bare `return` is allowed | ⬜ | ⬜ | |
| LOX-SEM-112 | A class prints as its name (e.g. `"Foo"`) | ⬜ | ⬜ | |
| LOX-SEM-113 | An instance prints as `"ClassName instance"` | ⬜ | ⬜ | |
| LOX-SEM-114 | Only instances have properties. Getting or setting one on any other value is a runtime error | ⬜ | ⬜ | |

### Inheritance

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-120 | A class may inherit from one superclass via `class Sub < Super {}` | ⬜ | ⬜ | |
| LOX-SEM-121 | The superclass expression must evaluate to a class at runtime; otherwise runtime error | ⬜ | ⬜ | |
| LOX-SEM-122 | A class cannot inherit from itself (compile-time error) | ⬜ | ⬜ | |
| LOX-SEM-123 | A subclass inherits all methods from its superclass, including `init()` | ⬜ | ⬜ | |
| LOX-SEM-124 | Method resolution: check subclass first, then walk up the superclass chain | ⬜ | ⬜ | |
| LOX-SEM-125 | A subclass method with the same name as a superclass method overrides it | ⬜ | ⬜ | |
| LOX-SEM-126 | `super.method()` looks up the method starting from the superclass of the *class containing the super expression* | ⬜ | ⬜ | |
| LOX-SEM-127 | `super` binds `this` to the current instance (same object, different method resolution start) | ⬜ | ⬜ | |
| LOX-SEM-128 | `super` is only valid inside a method of a class that has a superclass | ⬜ | ⬜ | |
| LOX-SEM-129 | Using `super` in a class with no superclass is a compile-time error | ⬜ | ⬜ | |

### Variable Resolution (Static Analysis)

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-140 | A resolver pass runs between parsing and interpretation | ✅ `resolver::resolve` | ✅ same code | `every_error_is_reported` |
| LOX-SEM-141 | Local variables are resolved to a depth (number of enclosing scopes) | ✅ `resolver::depth_of` | ✅ same code | `depth_counts_the_scopes_in_between`, `a_variable_keeps_its_meaning_when_a_later_one_shadows_it` |
| LOX-SEM-142 | Global variables are not resolved; they are looked up dynamically at runtime | ✅ `resolver::depth_of` | ✅ same code | `globals_and_unknown_names_have_no_depth`, `globals_are_found_at_runtime` |
| LOX-SEM-143 | Reading a local variable in its own initializer is a compile-time error | ✅ `resolver::expression` | ✅ same code | `local_in_its_own_initializer_is_an_error` |
| LOX-SEM-144 | Declaring two variables with the same name in the same local scope is a compile-time error | ✅ `resolver::declare` | ✅ same code | `duplicate_local_is_an_error` |
| LOX-SEM-145 | `return` at the top level (outside any function) is a compile-time error | ✅ `resolver::statement` | ✅ same code | `return_outside_a_function_is_an_error` |
| LOX-SEM-146 | Parameters and the function body share one scope, so `fun f(a) { var a; }` is a compile-time error | ✅ `resolver::function` | ✅ same code | `parameters_and_body_share_one_scope`, `duplicate_local_is_an_error` |

### Memory

| ID | Rule | Interpreter | Compiler | Tests |
|---|---|---|---|---|
| LOX-SEM-150 | Memory that the program can't reach any more is freed automatically | 🔶 `Rc` | ⬜ | **none** |

- **Interpreter:** reference counting frees strings and most scopes. It never frees a function declared inside
  another function or a block: its scope holds the function, and the function holds its scope, so neither count
  reaches zero.
  300,000 calls of a function that declares another one use 115 MB.
- **Compiler:** the heap only grows. See "Heap memory" in [[lox-rs/COMPILER]].

---

## LOX-ERR: Error Conditions Summary

*Cross-references to rules above. Organized by phase.*

### Scan-Time Errors

| ID | Rule | Triggers | Interpreter | Compiler | Tests |
|---|---|---|---|---|---|
| LOX-ERR-001 | Unterminated string literal | LOX-LEX-008 | ✅ | ✅ | `unterminated_string_sets_error` |
| LOX-ERR-002 | Unexpected character | LOX-LEX-016 | ✅ | ✅ | `unexpected_char_sets_error` |

### Parse-Time Errors

| ID | Rule | Triggers | Interpreter | Compiler | Tests |
|---|---|---|---|---|---|
| LOX-ERR-010 | Missing `;` after statement | LOX-SYN-010, LOX-SYN-011, LOX-SYN-003 | ✅ | ✅ | `missing_semicolon_sets_error` |
| LOX-ERR-011 | Missing `)` after expression or arguments | LOX-SYN-033, LOX-SYN-028 | ✅ | ✅ | `unclosed_paren_sets_error` |
| LOX-ERR-012 | Missing `}` after block | LOX-SYN-012 | ✅ | ✅ | `syntax_errors::missing_brace_is_an_error` |
| LOX-ERR-013 | Expect expression (unexpected token in primary position) | LOX-SYN-033 | ✅ | ✅ | `loxcraft/print/missing_argument` |
| LOX-ERR-014 | Invalid assignment target (e.g. `a + b = c`) | LOX-SYN-020 | ✅ | ✅ | `loxcraft/assignment/infix_operator`, `syntax_errors::invalid_assignment_target_is_reported_at_the_equals_sign` |
| LOX-ERR-015 | More than 255 parameters | LOX-SYN-035 | ✅ | ✅ | `loxcraft/function/too_many_parameters`, `syntax_errors::too_many_parameters_are_reported_at_the_first_extra_one` |
| LOX-ERR-016 | More than 255 arguments | LOX-SYN-034 | ✅ | ✅ | `loxcraft/function/too_many_arguments`, `syntax_errors::too_many_arguments_are_reported_at_the_first_extra_one` |

### Compile-Time Errors (Resolver)

| ID | Rule | Triggers | Interpreter | Compiler | Tests |
|---|---|---|---|---|---|
| LOX-ERR-020 | Variable read in its own initializer | LOX-SEM-143 | ✅ | ✅ | `local_in_its_own_initializer_is_an_error` |
| LOX-ERR-021 | Duplicate variable in same local scope | LOX-SEM-144 | ✅ | ✅ | `duplicate_local_is_an_error` |
| LOX-ERR-022 | `return` at top level | LOX-SEM-145 | ✅ | ✅ | `return_outside_a_function_is_an_error` |
| LOX-ERR-023 | `this` outside of a class method | LOX-SEM-108 | ⬜ | ⬜ | |
| LOX-ERR-024 | Return value from `init()` | LOX-SEM-111 | ⬜ | ⬜ | |
| LOX-ERR-025 | `super` outside of a class | LOX-SEM-128 | ⬜ | ⬜ | |
| LOX-ERR-026 | `super` in a class with no superclass | LOX-SEM-129 | ⬜ | ⬜ | |
| LOX-ERR-027 | A class inheriting from itself | LOX-SEM-122 | ⬜ | ⬜ | |

### Runtime Errors

| ID | Rule | Triggers | Interpreter | Compiler | Tests |
|---|---|---|---|---|---|
| LOX-ERR-030 | Operand must be a number (unary `-`) | LOX-SEM-029 | ✅ | ✅ | `loxcraft/operator/negate_nonnum`, `compiled/error_negate` |
| LOX-ERR-031 | Operands must be numbers (binary `-`, `*`, `/`) | LOX-SEM-025 | ✅ | ✅ | `loxcraft/operator/divide_nonnum_num`, `compiled/error_multiply` |
| LOX-ERR-032 | Operands must be two numbers or two strings (`+`) | LOX-SEM-028 | ✅ | ✅ | `number_plus_string_is_error`, `compiled/error_add` |
| LOX-ERR-033 | Operands must be numbers (comparison) | LOX-SEM-035 | ✅ | ✅ | `loxcraft/operator/less_num_nonnum`, `compiled/error_compare` |
| LOX-ERR-034 | Undefined variable | LOX-SEM-053 | ✅ | ✅ | `undefined_variable_is_runtime_error`, `compiled/error_undefined_read` |
| LOX-ERR-035 | Undefined variable on assignment | LOX-SEM-055 | ✅ | ✅ | `loxcraft/assignment/undefined`, `compiled/error_undefined_assign` |
| LOX-ERR-036 | Can only call functions and classes | LOX-SEM-084 | ✅ | ✅ | `calling_a_non_callable_is_an_error`, `compiled/error_call_nil` |
| LOX-ERR-037 | Wrong number of arguments | LOX-SEM-083 | ✅ | ✅ | `wrong_argument_count_is_an_error`, `compiled/error_too_many` |
| LOX-ERR-038 | Undefined property on get | LOX-SEM-104 | ⬜ | ⬜ | |
| LOX-ERR-039 | Only instances have properties (get on non-instance) | LOX-SEM-114 | ⬜ | ⬜ | |
| LOX-ERR-040 | Only instances have fields (set on non-instance) | LOX-SEM-114 | ⬜ | ⬜ | |
| LOX-ERR-041 | Superclass must be a class | LOX-SEM-121 | ⬜ | ⬜ | |
| LOX-ERR-042 | Stack overflow, from calls nested too deeply | LOX-SEM-082 | ❌ crashes | ✅ | `loxcraft/limit/stack_overflow` |

---

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 64 | Incorrect usage (wrong number of CLI arguments) |
| 65 | Rejected before running: a scan, parse or resolver error, or something the compiler doesn't support |
| 66 | The script can't be read |
| 70 | Runtime error |

---

## How to Use This Spec

1. **During implementation:** Before coding a feature, find the spec items it must satisfy
2. **Writing tests:** Each LOX-ERR item needs at least one test; each LOX-SEM item needs at least one
3. **Filling the trace:** Update the status, code and test columns, and the table in "Where We Stand", as part of each step
4. **Reviewing:** If a test fails, trace back to the spec item to understand the expected behavior
5. **Completeness check:** When no rule is marked ⬜ or ❌, lox-rs is complete

This is a living document. Update it as edge cases are discovered.
