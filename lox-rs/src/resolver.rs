use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{Expr, FunctionDecl, Stmt};
use crate::token::Token;

/// Works out, before the program runs, which variable each name refers to.
///
/// It writes the answer into the tree: `Some(depth)` is the number of scopes
/// to walk outward, and `None` means global. For that to be right it must
/// open a scope exactly where the interpreter does: one per block, and one
/// per function for its parameters and body together.
pub struct Resolver {
    /// Local scopes, innermost last. A name maps to `false` while its
    /// initializer is being resolved, and to `true` once it can be used.
    /// Globals are not tracked.
    scopes: Vec<HashMap<String, bool>>,
    in_function: bool,
    errors: Vec<String>,
}

impl Resolver {
    /// Resolve a whole program, or report everything that is wrong with it.
    pub fn resolve(statements: &mut [Stmt]) -> Result<(), Vec<String>> {
        let mut resolver = Resolver {
            scopes: Vec::new(),
            in_function: false,
            errors: Vec::new(),
        };
        resolver.statements(statements);
        if resolver.errors.is_empty() {
            Ok(())
        } else {
            Err(resolver.errors)
        }
    }

    // ── Walking the tree ──────────────────────────────────────

    fn statements(&mut self, statements: &mut [Stmt]) {
        for stmt in statements {
            self.statement(stmt);
        }
    }

    fn statement(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::Expression { expression } | Stmt::Print { expression } => {
                self.expression(expression)
            }
            Stmt::Var { name, initializer } => {
                self.declare(name);
                if let Some(expr) = initializer {
                    self.expression(expr);
                }
                self.define(name);
            }
            Stmt::Block { statements } => {
                self.scopes.push(HashMap::new());
                self.statements(statements);
                self.scopes.pop();
            }
            // Both branches, and a loop body once: every path is checked,
            // whichever one the program ends up taking.
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.expression(condition);
                self.statement(then_branch);
                if let Some(else_stmt) = else_branch {
                    self.statement(else_stmt);
                }
            }
            Stmt::While { condition, body } => {
                self.expression(condition);
                self.statement(body);
            }
            Stmt::Function(declaration) => {
                // Usable straight away, so that the body can call itself.
                self.declare(&declaration.name);
                self.define(&declaration.name);
                let declaration = Rc::get_mut(declaration)
                    .expect("the tree is resolved before anything shares it");
                self.function(declaration);
            }
            Stmt::Return { keyword, value } => {
                if !self.in_function {
                    self.error(keyword, "Can't return from top-level code.");
                }
                if let Some(expr) = value {
                    self.expression(expr);
                }
            }
        }
    }

    fn function(&mut self, declaration: &mut FunctionDecl) {
        let enclosing = std::mem::replace(&mut self.in_function, true);
        self.scopes.push(HashMap::new());
        for param in &declaration.params {
            self.declare(param);
            self.define(param);
        }
        self.statements(&mut declaration.body);
        self.scopes.pop();
        self.in_function = enclosing;
    }

    fn expression(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Variable { name, depth } => {
                let initialized = self.scopes.last().and_then(|s| s.get(&name.lexeme));
                if initialized == Some(&false) {
                    self.error(name, "Can't read local variable in its own initializer.");
                }
                *depth = self.depth_of(name);
            }
            Expr::Assign { name, value, depth } => {
                self.expression(value);
                *depth = self.depth_of(name);
            }
            Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
                self.expression(left);
                self.expression(right);
            }
            Expr::Unary { right, .. } => self.expression(right),
            Expr::Grouping { expression } => self.expression(expression),
            Expr::Call {
                callee, arguments, ..
            } => {
                self.expression(callee);
                for argument in arguments {
                    self.expression(argument);
                }
            }
            Expr::Literal { .. } => {}
        }
    }

    // ── Scopes ────────────────────────────────────────────────

    fn declare(&mut self, name: &Token) {
        let Some(scope) = self.scopes.last_mut() else {
            return;
        };
        if scope.insert(name.lexeme.clone(), false).is_some() {
            self.error(name, "Already a variable with this name in this scope.");
        }
    }

    fn define(&mut self, name: &Token) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.lexeme.clone(), true);
        }
    }

    /// How many scopes outward `name` lives, or `None` if it isn't local.
    fn depth_of(&self, name: &Token) -> Option<usize> {
        self.scopes
            .iter()
            .rev()
            .position(|scope| scope.contains_key(&name.lexeme))
    }

    fn error(&mut self, token: &Token, message: &str) {
        self.errors.push(format!(
            "[line {}] Error at '{}': {message}",
            token.line, token.lexeme
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;
    use crate::scanner::Scanner;

    fn resolve(source: &str) -> Result<Vec<Stmt>, Vec<String>> {
        let mut parser = Parser::new(Scanner::new(source).scan_tokens());
        let mut stmts = parser.parse();
        assert!(!parser.had_error, "Test source must parse");
        Resolver::resolve(&mut stmts).map(|()| stmts)
    }

    fn errors(source: &str) -> Vec<String> {
        resolve(source).expect_err("Expected a resolver error")
    }

    /// Depths of the variables that stand alone as statements, in order.
    fn depths(source: &str) -> Vec<Option<usize>> {
        fn walk(stmts: &[Stmt], found: &mut Vec<Option<usize>>) {
            for stmt in stmts {
                match stmt {
                    Stmt::Block { statements } => walk(statements, found),
                    Stmt::Function(declaration) => walk(&declaration.body, found),
                    Stmt::Expression {
                        expression: Expr::Variable { depth, .. } | Expr::Assign { depth, .. },
                    } => found.push(*depth),
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        walk(&resolve(source).expect("Expected no errors"), &mut found);
        found
    }

    // ── Depths ────────────────────────────────────────────────

    #[test]
    fn depth_counts_the_scopes_in_between() {
        // LOX-SEM-141
        assert_eq!(
            depths("{ var a; a; { a; { a = 1; } } }"),
            [Some(0), Some(1), Some(2)]
        );
    }

    #[test]
    fn globals_and_unknown_names_have_no_depth() {
        // LOX-SEM-142
        assert_eq!(depths("var a; a; { a; missing; }"), [None, None, None]);
    }

    #[test]
    fn parameters_and_body_share_one_scope() {
        assert_eq!(
            depths("fun f(p) { var v; p; v; { p; } }"),
            [Some(0), Some(0), Some(1)]
        );
    }

    #[test]
    fn a_later_declaration_does_not_change_an_earlier_use() {
        let source = "var a; { fun show() { a; } var a; a; }";
        assert_eq!(depths(source), [None, Some(0)]);
    }

    // ── Errors ────────────────────────────────────────────────

    #[test]
    fn local_in_its_own_initializer_is_an_error() {
        // LOX-SEM-143
        let expected = ["[line 1] Error at 'a': Can't read local variable in its own initializer."];
        assert_eq!(errors("{ var a = a; }"), expected);
        assert_eq!(errors("var a = 1; { var a = a + 1; }"), expected);
        assert!(resolve("var a = 1; var a = a + 1;").is_ok());
    }

    #[test]
    fn duplicate_local_is_an_error() {
        // LOX-SEM-144
        let expected = ["[line 1] Error at 'a': Already a variable with this name in this scope."];
        assert_eq!(errors("{ var a; var a; }"), expected);
        assert_eq!(errors("fun f(a, a) {}"), expected);
        assert_eq!(errors("fun f(a) { var a; }"), expected);
        assert!(resolve("var a; var a; { var a; { var a; } }").is_ok());
    }

    #[test]
    fn return_outside_a_function_is_an_error() {
        // LOX-SEM-145. In the last case a function has just ended.
        let expected = ["[line 1] Error at 'return': Can't return from top-level code."];
        assert_eq!(errors("return 1;"), expected);
        assert_eq!(errors("while (true) { return; }"), expected);
        assert_eq!(errors("fun f() { fun g() {} return; } return;"), expected);
    }

    #[test]
    fn every_error_is_reported() {
        let source = "return;\nif (false) { var a = a; }\nfun f(b, b) {}";
        let lines: Vec<String> = errors(source).iter().map(|e| e[..8].to_string()).collect();
        assert_eq!(lines, ["[line 1]", "[line 2]", "[line 3]"]);
    }

    #[test]
    fn every_part_of_the_tree_is_visited() {
        // One bad `a` planted in each place that can hold an expression.
        for bad in ["-a", "(a)", "a + 1", "1 + a", "a or 1", "1 or a", "a()", "f(1, a)", "b = a"] {
            assert_eq!(errors(&format!("{{ var a = {bad}; }}")).len(), 1, "{bad}");
        }
        // And one bad `return` in each place that can hold a statement.
        for bad in [
            "{ return; }",
            "if (true) return;",
            "if (true) 1; else return;",
            "while (true) return;",
            "for (;;) return;",
        ] {
            assert_eq!(errors(bad).len(), 1, "{bad}");
        }
        // Statements that hold an expression, inside a function.
        for bad in ["print a;", "a;", "return a;", "if (a) 1;", "while (a) 1;", "{ a; }"] {
            let source = format!("fun f(a) {{ {{ {bad} }} }}");
            let tree = format!("{:?}", resolve(&source).unwrap());
            assert!(tree.contains("depth: Some("), "{bad}");
        }
    }
}
