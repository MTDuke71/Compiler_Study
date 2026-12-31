use std::rc::Rc;

use crate::ast::{Expr, Stmt};
use crate::callable::{Clock, LoxFunction};
use crate::environment::Environment;
use crate::token::{Literal, TokenType};

/// Why a statement stopped before reaching its end.
///
/// Only statements can produce a `Return`. Expressions fail with a plain
/// `String`, so a `return` cannot leak past the call that catches it.
#[derive(Debug)]
pub enum Unwind {
    Error(String),
    Return(Literal),
}

/// Lets `?` turn a failed expression into a failed statement.
impl From<String> for Unwind {
    fn from(message: String) -> Self {
        Unwind::Error(message)
    }
}

/// Runs a program that the resolver has already been over.
pub struct Interpreter {
    /// The current scope.
    pub environment: Environment,
    /// The outermost scope, always at hand.
    globals: Environment,
    pub had_runtime_error: bool,
}

impl Interpreter {
    pub fn new() -> Self {
        let globals = Environment::new();

        // Native functions are ordinary global variables that hold a callable.
        globals.define("clock", Literal::Callable(Rc::new(Clock)));

        Interpreter {
            environment: globals.clone(),
            globals,
            had_runtime_error: false,
        }
    }

    pub fn interpret(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            if let Err(unwind) = self.execute(stmt) {
                let msg = match unwind {
                    Unwind::Error(msg) => msg,
                    Unwind::Return(_) => unreachable!("the resolver rejects this"),
                };
                eprintln!("Runtime error: {msg}");
                self.had_runtime_error = true;
                return;
            }
        }
    }

    // ── Statements ────────────────────────────────────────────

    fn execute(&mut self, stmt: &Stmt) -> Result<(), Unwind> {
        match stmt {
            Stmt::Expression { expression } => {
                self.evaluate(expression)?;
            }
            Stmt::Print { expression } => {
                let value = self.evaluate(expression)?;
                println!("{value}");
            }
            Stmt::Var { name, initializer } => {
                let value = match initializer {
                    Some(expr) => self.evaluate(expr)?,
                    None => Literal::Nil,
                };
                self.environment.define(&name.lexeme, value);
            }
            Stmt::Block { statements } => {
                let scope = Environment::with_enclosing(&self.environment);
                self.execute_block(statements, scope)?;
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                if is_truthy(&self.evaluate(condition)?) {
                    self.execute(then_branch)?;
                } else if let Some(else_stmt) = else_branch {
                    self.execute(else_stmt)?;
                }
            }
            Stmt::While { condition, body } => {
                while is_truthy(&self.evaluate(condition)?) {
                    self.execute(body)?;
                }
            }
            Stmt::Function(declaration) => {
                let function = LoxFunction::new(
                    Rc::clone(declaration),
                    self.environment.clone(),
                );
                self.environment.define(
                    &declaration.name.lexeme,
                    Literal::Callable(Rc::new(function)),
                );
            }
            Stmt::Return { value, .. } => {
                let value = match value {
                    Some(expr) => self.evaluate(expr)?,
                    None => Literal::Nil,
                };
                return Err(Unwind::Return(value));
            }
        }
        Ok(())
    }

    /// Run statements in `scope`, then go back to the current one, however
    /// they ended. Blocks and function bodies both come through here.
    pub fn execute_block(
        &mut self,
        statements: &[Stmt],
        scope: Environment,
    ) -> Result<(), Unwind> {
        let previous = std::mem::replace(&mut self.environment, scope);
        let result = statements.iter().try_for_each(|stmt| self.execute(stmt));
        self.environment = previous;
        result
    }

    /// The scope a resolved variable lives in.
    fn scope_at(&self, depth: Option<usize>) -> &Environment {
        match depth {
            Some(depth) => self.environment.ancestor(depth),
            None => &self.globals,
        }
    }

    // ── Expressions ───────────────────────────────────────────

    fn evaluate(&mut self, expr: &Expr) -> Result<Literal, String> {
        match expr {
            Expr::Literal { value } => Ok(value.clone()),

            Expr::Grouping { expression } => self.evaluate(expression),

            Expr::Unary { operator, right } => {
                let right = self.evaluate(right)?;
                match operator.token_type {
                    TokenType::Minus => match right {
                        Literal::Number(n) => Ok(Literal::Number(-n)),
                        _ => Err("Operand must be a number.".to_string()),
                    },
                    TokenType::Bang => Ok(Literal::Bool(!is_truthy(&right))),
                    _ => Err("Unknown unary operator.".to_string()),
                }
            }

            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.evaluate(left)?;
                let right = self.evaluate(right)?;

                match operator.token_type {
                    TokenType::Minus => number_op(&left, &right, |a, b| Literal::Number(a - b)),
                    TokenType::Slash => number_op(&left, &right, |a, b| Literal::Number(a / b)),
                    TokenType::Star => number_op(&left, &right, |a, b| Literal::Number(a * b)),
                    TokenType::Plus => match (&left, &right) {
                        (Literal::Number(a), Literal::Number(b)) => Ok(Literal::Number(a + b)),
                        (Literal::String(a), Literal::String(b)) => {
                            Ok(Literal::String(format!("{a}{b}")))
                        }
                        _ => Err("Operands must be two numbers or two strings.".to_string()),
                    },
                    TokenType::Greater => number_op(&left, &right, |a, b| Literal::Bool(a > b)),
                    TokenType::GreaterEqual => {
                        number_op(&left, &right, |a, b| Literal::Bool(a >= b))
                    }
                    TokenType::Less => number_op(&left, &right, |a, b| Literal::Bool(a < b)),
                    TokenType::LessEqual => {
                        number_op(&left, &right, |a, b| Literal::Bool(a <= b))
                    }
                    TokenType::BangEqual => Ok(Literal::Bool(left != right)),
                    TokenType::EqualEqual => Ok(Literal::Bool(left == right)),
                    _ => Err("Unknown binary operator.".to_string()),
                }
            }

            Expr::Variable { name, depth } => self.scope_at(*depth).get(&name.lexeme),

            Expr::Assign { name, value, depth } => {
                let val = self.evaluate(value)?;
                self.scope_at(*depth).assign(&name.lexeme, val.clone())?;
                Ok(val)
            }

            Expr::Logical {
                left,
                operator,
                right,
            } => {
                let left_val = self.evaluate(left)?;
                match operator.token_type {
                    TokenType::Or => {
                        if is_truthy(&left_val) {
                            return Ok(left_val);
                        }
                    }
                    TokenType::And => {
                        if !is_truthy(&left_val) {
                            return Ok(left_val);
                        }
                    }
                    _ => {}
                }
                self.evaluate(right)
            }

            Expr::Call {
                callee,
                paren,
                arguments,
            } => {
                // 1. The callee is an expression like any other.
                let callee = self.evaluate(callee)?;

                // 2. Arguments, left to right. The first error stops the call.
                let mut args = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    args.push(self.evaluate(argument)?);
                }

                // 3. Is it callable at all?
                let Literal::Callable(function) = callee else {
                    return Err(format!(
                        "[line {}] Can only call functions and classes.",
                        paren.line
                    ));
                };

                // 4. Does the argument count match?
                if args.len() != function.arity() {
                    return Err(format!(
                        "[line {}] Expected {} arguments but got {}.",
                        paren.line,
                        function.arity(),
                        args.len()
                    ));
                }

                // 5. Hand over control.
                function.call(self, args)
            }
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────

fn is_truthy(literal: &Literal) -> bool {
    match literal {
        Literal::Nil => false,
        Literal::Bool(b) => *b,
        _ => true,
    }
}

fn number_op(
    left: &Literal,
    right: &Literal,
    op: impl Fn(f64, f64) -> Literal,
) -> Result<Literal, String> {
    match (left, right) {
        (Literal::Number(a), Literal::Number(b)) => Ok(op(*a, *b)),
        _ => Err("Operands must be numbers.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Stmt;
    use crate::parser::Parser;
    use crate::resolver::Resolver;
    use crate::scanner::Scanner;

    /// Scan → parse → evaluate a single expression (no trailing semicolon needed).
    fn eval(expr_source: &str) -> Result<Literal, String> {
        let source = format!("{expr_source};");
        let mut scanner = Scanner::new(&source);
        let tokens = scanner.scan_tokens();
        let mut parser = Parser::new(tokens);
        let stmts = parser.parse();
        let mut interp = Interpreter::new();
        match stmts.into_iter().next() {
            Some(Stmt::Expression { expression }) => interp.evaluate(&expression),
            _ => Err("Expected expression statement".to_string()),
        }
    }

    /// Run full Lox source; returns true if a runtime error occurred.
    fn run(source: &str) -> bool {
        let mut scanner = Scanner::new(source);
        let tokens = scanner.scan_tokens();
        let mut parser = Parser::new(tokens);
        let mut stmts = parser.parse();
        Resolver::resolve(&mut stmts).expect("Test source must resolve");
        let mut interp = Interpreter::new();
        interp.interpret(&stmts);
        interp.had_runtime_error
    }

    // ── Literals ──────────────────────────────────────────────

    #[test]
    fn number_literal() {
        assert_eq!(eval("42"), Ok(Literal::Number(42.0)));
    }

    #[test]
    fn string_literal() {
        assert_eq!(eval(r#""hello""#), Ok(Literal::String("hello".to_string())));
    }

    #[test]
    fn bool_literal() {
        assert_eq!(eval("true"), Ok(Literal::Bool(true)));
        assert_eq!(eval("false"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn nil_literal() {
        assert_eq!(eval("nil"), Ok(Literal::Nil));
    }

    // ── Arithmetic ────────────────────────────────────────────

    #[test]
    fn arithmetic_precedence() {
        // * binds tighter: 2 + (3 * 4) = 14
        assert_eq!(eval("2 + 3 * 4"), Ok(Literal::Number(14.0)));
    }

    #[test]
    fn operators_group_from_the_left() {
        // Each would give a different answer grouped from the right.
        for (source, expected) in [
            ("10 - 3 - 2", Literal::Number(5.0)),
            ("10 - 3 + 2", Literal::Number(9.0)),
            ("16 / 4 / 2", Literal::Number(2.0)),
            ("16 / 4 * 2", Literal::Number(8.0)),
            ("1 == 1 == true", Literal::Bool(true)),
            ("3 == 3 != false", Literal::Bool(true)),
        ] {
            assert_eq!(eval(source), Ok(expected), "{source}");
        }
    }

    #[test]
    fn subtraction() {
        assert_eq!(eval("10 - 3"), Ok(Literal::Number(7.0)));
    }

    #[test]
    fn division() {
        assert_eq!(eval("10 / 4"), Ok(Literal::Number(2.5)));
    }

    #[test]
    fn unary_negate() {
        assert_eq!(eval("-5"), Ok(Literal::Number(-5.0)));
    }

    // ── Unary bang ────────────────────────────────────────────

    #[test]
    fn bang_true_is_false() {
        assert_eq!(eval("!true"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn bang_nil_is_true() {
        // nil is falsy, so !nil = true
        assert_eq!(eval("!nil"), Ok(Literal::Bool(true)));
    }

    #[test]
    fn bang_number_is_false() {
        // any number is truthy
        assert_eq!(eval("!42"), Ok(Literal::Bool(false)));
    }

    // ── Strings ───────────────────────────────────────────────

    #[test]
    fn string_concatenation() {
        assert_eq!(
            eval(r#""foo" + "bar""#),
            Ok(Literal::String("foobar".to_string()))
        );
    }

    #[test]
    fn number_plus_string_is_error() {
        assert!(eval(r#"1 + "oops""#).is_err());
    }

    // ── Comparisons ───────────────────────────────────────────

    #[test]
    fn comparison_greater() {
        assert_eq!(eval("3 > 2"), Ok(Literal::Bool(true)));
        assert_eq!(eval("2 > 3"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn comparison_less_equal() {
        assert_eq!(eval("1 <= 1"), Ok(Literal::Bool(true)));
        assert_eq!(eval("2 <= 1"), Ok(Literal::Bool(false)));
    }

    // ── Equality ──────────────────────────────────────────────

    #[test]
    fn nil_equals_nil() {
        assert_eq!(eval("nil == nil"), Ok(Literal::Bool(true)));
    }

    #[test]
    fn inequality() {
        assert_eq!(eval("1 != 2"), Ok(Literal::Bool(true)));
        assert_eq!(eval("1 != 1"), Ok(Literal::Bool(false)));
    }

    // ── Logical ───────────────────────────────────────────────

    #[test]
    fn logical_and() {
        assert_eq!(eval("true and true"),  Ok(Literal::Bool(true)));
        assert_eq!(eval("true and false"), Ok(Literal::Bool(false)));
        assert_eq!(eval("false and true"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn logical_or() {
        assert_eq!(eval("true or false"),  Ok(Literal::Bool(true)));
        assert_eq!(eval("false or false"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn logical_and_returns_left_on_falsy() {
        // Lox returns the actual value, not a bool — nil and 2 => nil
        assert_eq!(eval("nil and 2"), Ok(Literal::Nil));
    }

    #[test]
    fn logical_or_short_circuits_on_truthy() {
        // 1 or 2 => 1 (left is returned, right never evaluated)
        assert_eq!(eval("1 or 2"), Ok(Literal::Number(1.0)));
    }

    // ── Variables ─────────────────────────────────────────────

    #[test]
    fn variable_declaration_no_error() {
        assert!(!run("var x = 10;"), "Expected no runtime error");
    }

    #[test]
    fn variable_assignment_no_error() {
        assert!(!run("var x = 1; x = 2;"), "Expected no runtime error");
    }

    #[test]
    fn undefined_variable_is_runtime_error() {
        assert!(run("print x;"), "Expected runtime error for undefined var");
    }

    #[test]
    fn block_scoping_does_not_leak() {
        // x is defined only inside the block; using it outside should error
        assert!(run("{ var x = 1; } print x;"));
    }

    // ── Control flow ──────────────────────────────────────────

    #[test]
    fn if_true_branch_runs() {
        // If this completes without runtime error the then-branch ran
        assert!(!run("var x = 0; if (true) { x = 1; }"));
    }

    #[test]
    fn while_false_never_runs() {
        assert!(!run("while (false) { print undefined_var; }"));
    }

    // ── Callables (Step 1A) ───────────────────────────────────

    /// The error message an expression fails with.
    fn eval_err(expr_source: &str) -> String {
        eval(expr_source).expect_err("Expected a runtime error")
    }

    #[test]
    fn clock_returns_seconds_since_epoch() {
        // LOX-SEM-091. 1.7e9 is Nov 2023: catches milliseconds and "since start-up".
        match eval("clock()") {
            Ok(Literal::Number(n)) => assert!(n > 1.7e9 && n < 1.0e11, "got {n}"),
            other => panic!("Expected a number, got {other:?}"),
        }
    }

    #[test]
    fn calling_a_non_callable_is_an_error() {
        // LOX-SEM-084. One case per non-callable Literal variant.
        for callee in [r#""text""#, "123", "true", "nil"] {
            let msg = eval_err(&format!("{callee}()"));
            assert_eq!(msg, "[line 1] Can only call functions and classes.");
        }
    }

    #[test]
    fn wrong_argument_count_is_an_error() {
        // LOX-SEM-083
        assert_eq!(
            eval_err("clock(1, 2)"),
            "[line 1] Expected 0 arguments but got 2."
        );
    }

    #[test]
    fn arguments_are_evaluated_before_the_callee_is_checked() {
        // Both halves are wrong; the argument's error must win.
        assert_eq!(eval_err("123(missing)"), "Undefined variable 'missing'.");
    }

    #[test]
    fn callables_are_first_class_values() {
        // LOX-SEM-081: store it, then call it through the new name.
        assert!(!run("var now = clock; print now() > 0;"));
    }

    #[test]
    fn callables_compare_by_identity() {
        assert_eq!(eval("clock == clock"), Ok(Literal::Bool(true)));
        assert_eq!(eval("clock == nil"), Ok(Literal::Bool(false)));
    }

    #[test]
    fn native_functions_print_as_native_fn() {
        assert_eq!(eval("clock").unwrap().to_string(), "<native fn>");
    }

    // ── Functions and return (Step 1B) ────────────────────────

    /// Feed source to an interpreter that may already have run something,
    /// the way the REPL does.
    fn feed(interp: &mut Interpreter, source: &str) {
        let tokens = Scanner::new(source).scan_tokens();
        let mut parser = Parser::new(tokens);
        let mut stmts = parser.parse();
        assert!(!parser.had_error, "Test source must parse");
        Resolver::resolve(&mut stmts).expect("Test source must resolve");
        interp.interpret(&stmts);
    }

    /// Run a program that must succeed, then read its global `result`.
    fn result_of(source: &str) -> Literal {
        let mut interp = Interpreter::new();
        feed(&mut interp, source);
        assert!(!interp.had_runtime_error, "Unexpected runtime error");
        interp.environment.get("result").unwrap()
    }

    #[test]
    fn call_returns_a_value() {
        // LOX-SEM-082, 085. The `+ 1` checks that a number comes back, not text.
        let source = "fun add(a, b) { return a + b; } var result = add(1, 2) + 1;";
        assert_eq!(result_of(source), Literal::Number(4.0));
    }

    #[test]
    fn a_variable_can_change_its_type() {
        // LOX-SEM-006
        let global = "var a = 1; a = nil; a = \"x\"; var result = a + a;";
        assert_eq!(result_of(global), Literal::String("xx".to_string()));

        let local = "var result; { var a = \"x\"; a = true; a = 2; result = a + a; }";
        assert_eq!(result_of(local), Literal::Number(4.0));
    }

    #[test]
    fn falling_off_the_end_returns_nil() {
        // LOX-SEM-087
        let source = "fun f() { 1 + 1; } var result = f();";
        assert_eq!(result_of(source), Literal::Nil);
    }

    #[test]
    fn bare_return_returns_nil_and_stops() {
        // LOX-SEM-086
        let source = "var result = 1; fun f() { return; result = 2; } var r = f();
                      if (r != nil) result = 3;";
        assert_eq!(result_of(source), Literal::Number(1.0));
    }

    #[test]
    fn return_escapes_nested_blocks_and_loops() {
        let source = "fun f() {
                          for (var i = 0; true; i = i + 1) {
                              while (true) { { if (i == 3) return i; } i = i + 1; }
                          }
                      }
                      var result = f();";
        assert_eq!(result_of(source), Literal::Number(3.0));
    }

    #[test]
    fn recursion_gives_each_call_its_own_parameters() {
        // `n` is read again after fib(n - 1) comes back.
        let source = "fun fib(n) { if (n < 2) return n; return fib(n - 1) + fib(n - 2); }
                      var result = fib(15);";
        assert_eq!(result_of(source), Literal::Number(610.0));
    }

    #[test]
    fn functions_can_be_passed_and_returned() {
        // LOX-SEM-081
        let source = "fun double(x) { return x * 2; }
                      fun twice(f, x) { return f(f(x)); }
                      fun pick() { return double; }
                      var result = twice(pick(), 5);";
        assert_eq!(result_of(source), Literal::Number(20.0));
    }

    #[test]
    fn functions_can_change_globals() {
        let source = "var result = 0; fun bump() { result = result + 1; }
                      { var local = 1; bump(); bump(); }";
        assert_eq!(result_of(source), Literal::Number(2.0));
    }

    #[test]
    fn callee_does_not_see_the_callers_locals() {
        // Lexical scope: `x` means the global, whoever is calling.
        let source = r#"var x = "global"; fun show() { return x; }
                        fun caller() { var x = "caller's"; return show(); }
                        var result = caller();"#;
        assert_eq!(result_of(source), Literal::String("global".to_string()));
    }

    #[test]
    fn caller_gets_its_locals_back() {
        let source = "fun f(x) { var y = 100; { var z = x; return z; } }
                      var result;
                      { var y = 1; f(50); result = y; }";
        assert_eq!(result_of(source), Literal::Number(1.0));
    }

    #[test]
    fn scopes_are_restored_after_an_error_inside_a_call() {
        // The REPL keeps going after an error, so globals must survive it.
        let mut interp = Interpreter::new();
        feed(&mut interp, "var g = 7; fun bad(p) { { g = 8; return missing; } }");
        feed(&mut interp, "{ var local = 1; bad(2); }");
        assert!(interp.had_runtime_error);
        // 8, not 7: proves the body ran before it failed.
        assert_eq!(interp.environment.get("g"), Ok(Literal::Number(8.0)));
        assert!(interp.environment.get("p").is_err());
        assert!(interp.environment.get("local").is_err());
    }

    #[test]
    fn lox_functions_check_arity_and_print_their_name() {
        let mut interp = Interpreter::new();
        feed(&mut interp, "fun add(a, b) { return a + b; }");
        let add = interp.environment.get("add").unwrap();
        assert_eq!(add.to_string(), "<fn add>");
        feed(&mut interp, "add(1);");
        assert!(interp.had_runtime_error);
    }

    // ── Closures (Step 1C) ────────────────────────────────────

    const MAKE_COUNTER: &str = "fun makeCounter() {
                                    var i = 0;
                                    fun count() { i = i + 1; return i; }
                                    return count;
                                }";

    #[test]
    fn closure_keeps_its_variable_after_the_function_ends() {
        // LOX-SEM-088
        let source = format!("{MAKE_COUNTER} var c = makeCounter(); c(); c(); var result = c();");
        assert_eq!(result_of(&source), Literal::Number(3.0));
    }

    #[test]
    fn each_call_makes_a_separate_closure() {
        let source = format!(
            "{MAKE_COUNTER} var a = makeCounter(); var b = makeCounter();
             a(); a(); a(); var result = b();"
        );
        assert_eq!(result_of(&source), Literal::Number(1.0));
    }

    #[test]
    fn closures_in_one_scope_share_its_variables() {
        // LOX-SEM-090. One function writes, the other reads.
        let source = "var set; var get;
                      { var v = 1; fun s(x) { v = x; } fun g() { return v; } set = s; get = g; }
                      set(42); var result = get();";
        assert_eq!(result_of(source), Literal::Number(42.0));
    }

    #[test]
    fn closure_captures_the_variable_not_its_value() {
        let source = "var result;
                      { var v = 1; fun get() { return v; } v = 2; result = get(); }";
        assert_eq!(result_of(source), Literal::Number(2.0));
    }

    #[test]
    fn parameters_can_be_captured() {
        let source = "fun adder(n) { fun add(x) { return x + n; } return add; }
                      var add10 = adder(10); var add1 = adder(1);
                      var result = add10(5) * 100 + add1(5);";
        assert_eq!(result_of(source), Literal::Number(1506.0));
    }

    #[test]
    fn local_functions_can_recurse() {
        let source = "var result;
                      { fun fact(n) { if (n < 2) return 1; return n * fact(n - 1); }
                        result = fact(5); }";
        assert_eq!(result_of(source), Literal::Number(120.0));
    }

    #[test]
    fn closure_uses_the_declaring_scope_not_the_callers() {
        // LOX-SEM-089. Both scopes have an `x`, and neither is global.
        let source = r#"fun make() { var x = "declared"; fun get() { return x; } return get; }
                        fun caller(f) { var x = "caller's"; return f(); }
                        var result = caller(make());"#;
        assert_eq!(result_of(source), Literal::String("declared".to_string()));
    }

    #[test]
    fn loop_variable_is_shared_but_body_variables_are_not() {
        // `for` declares `i` once, outside the loop. `j` is new each time round.
        let source = "var get_i; var get_j;
                      for (var i = 0; i < 3; i = i + 1) {
                          var j = i;
                          fun gi() { return i; }
                          fun gj() { return j; }
                          if (i == 0) { get_i = gi; get_j = gj; }
                      }
                      var result = get_i() * 10 + get_j();";
        assert_eq!(result_of(source), Literal::Number(30.0));
    }

    #[test]
    fn debug_output_of_a_closure_is_finite() {
        // A function's scope contains the function, so a derived Debug
        // would print in circles until the stack ran out.
        let mut interp = Interpreter::new();
        feed(&mut interp, "fun f() {}");
        let f = interp.environment.get("f").unwrap();
        assert_eq!(format!("{f:?}"), "Callable(<fn f>)");
    }

    // ── Resolved variables (Phase 2) ──────────────────────────

    #[test]
    fn a_variable_keeps_its_meaning_when_a_later_one_shadows_it() {
        // The bug CI Ch 11 is built around. Both calls must see the global.
        let source = r#"var a = "global "; var result = "";
                        { fun show() { result = result + a; }
                          show(); var a = "block "; show(); }"#;
        assert_eq!(
            result_of(source),
            Literal::String("global global ".to_string())
        );
    }

    #[test]
    fn assignment_reaches_the_variable_it_was_written_for() {
        let source = "var a = 1; var result;
                      { fun set() { a = 2; } var a = 10; set(); result = a; }
                      result = result * 10 + a;";
        assert_eq!(result_of(source), Literal::Number(102.0));
    }

    #[test]
    fn shadowing_picks_the_nearest_variable() {
        let source = "var a = 1; var result;
                      { var a = 2; { var a = 3; { result = a; } result = result * 10 + a; }
                        result = result * 10 + a; }
                      result = result * 10 + a;";
        assert_eq!(result_of(source), Literal::Number(3321.0));
    }

    #[test]
    fn globals_are_found_at_runtime() {
        // LOX-SEM-142: `later` does not exist yet when `f` is declared.
        let source = "fun f() { return later; } var later = 7; var result = f();";
        assert_eq!(result_of(source), Literal::Number(7.0));
    }

    #[test]
    fn closures_survive_from_one_repl_line_to_the_next() {
        let mut interp = Interpreter::new();
        feed(&mut interp, MAKE_COUNTER);
        feed(&mut interp, "var c = makeCounter(); c();");
        feed(&mut interp, "{ var x = 1; { var y = 2; x + y; } }");
        feed(&mut interp, "var result = c();");
        assert_eq!(
            interp.environment.get("result"),
            Ok(Literal::Number(2.0))
        );
    }
}
