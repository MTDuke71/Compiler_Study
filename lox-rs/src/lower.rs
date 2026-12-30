//! Turns the tree into IR.

use std::collections::HashMap;

use crate::ast::{Expr, Stmt};
use crate::ir::{
    BinaryOp, Block, BlockId, Constant, Instr, Program, Terminator, UnaryOp, VReg, Variable,
};
use crate::token::{Literal, Token, TokenType};

/// Fails with a message for each statement that uses a part of Lox the
/// compiler doesn't support yet.
pub fn lower(statements: &[Stmt]) -> Result<Program, Vec<String>> {
    let mut lowerer = Lowerer {
        blocks: Vec::new(),
        vreg_count: 0,
        local_count: 0,
        scopes: Vec::new(),
        errors: Vec::new(),
    };
    lowerer.start_block();
    for stmt in statements {
        lowerer.stmt(stmt);
    }

    if !lowerer.errors.is_empty() {
        return Err(lowerer.errors);
    }
    Ok(Program {
        blocks: lowerer.blocks,
        vreg_count: lowerer.vreg_count,
        local_count: lowerer.local_count,
    })
}

struct Lowerer {
    /// Instructions are always added to the last block. A block returns until
    /// `end_block` says where it goes instead.
    blocks: Vec<Block>,
    vreg_count: usize,
    local_count: usize,
    /// Local scopes, innermost last. This has to match the resolver, which
    /// counted them to fill in each variable's depth.
    scopes: Vec<HashMap<String, Variable>>,
    errors: Vec<String>,
}

impl Lowerer {
    fn new_vreg(&mut self) -> VReg {
        let vreg = VReg(self.vreg_count);
        self.vreg_count += 1;
        vreg
    }

    fn new_local(&mut self, name: &str) -> Variable {
        let id = self.local_count;
        self.local_count += 1;
        Variable::Local { id, name: name.to_string() }
    }

    /// Adds a variable to the innermost scope. Returns None outside all scopes,
    /// where variables are global.
    fn declare_local(&mut self, name: &Token) -> Option<Variable> {
        if self.scopes.is_empty() {
            return None;
        }
        let local = self.new_local(&name.lexeme);
        self.scopes.last_mut().unwrap().insert(name.lexeme.clone(), local.clone());
        Some(local)
    }

    fn emit(&mut self, instr: Instr) {
        self.blocks.last_mut().unwrap().instrs.push(instr);
    }

    // ── Blocks ────────────────────────────────────────────────

    fn start_block(&mut self) -> BlockId {
        self.blocks.push(Block { instrs: Vec::new(), terminator: Terminator::Return });
        self.current_block()
    }

    fn current_block(&self) -> BlockId {
        BlockId(self.blocks.len() - 1)
    }

    /// Often called long after the block was filled, once the block it goes to
    /// exists. That keeps the blocks in the order of the source.
    fn end_block(&mut self, block: BlockId, terminator: Terminator) {
        self.blocks[block.0].terminator = terminator;
    }

    // ── Statements ────────────────────────────────────────────

    fn stmt(&mut self, stmt: &Stmt) {
        if let Err(error) = self.try_stmt(stmt) {
            self.errors.push(error);
        }
    }

    fn try_stmt(&mut self, stmt: &Stmt) -> Result<(), String> {
        match stmt {
            Stmt::Expression { expression } => {
                self.expr(expression)?;
            }
            Stmt::Print { expression } => {
                let value = self.expr(expression)?;
                self.emit(Instr::Print { value });
            }
            Stmt::Var { name, initializer } => {
                // Before the initializer, which may be unsupported. The resolver
                // has checked that the initializer doesn't use the variable.
                let local = self.declare_local(name);
                let value = match initializer {
                    Some(expr) => self.expr(expr)?,
                    None => self.constant(Constant::Nil),
                };
                self.emit(match local {
                    Some(local) => Instr::Store { to: local, value },
                    None => Instr::Define { global: name.lexeme.clone(), value },
                });
            }
            Stmt::Block { statements } => {
                self.scopes.push(HashMap::new());
                for stmt in statements {
                    self.stmt(stmt);
                }
                self.scopes.pop();
            }
            Stmt::If { condition, then_branch, else_branch } => {
                let condition = self.expr(condition)?;
                let before = self.current_block();

                let if_true = self.start_block();
                self.stmt(then_branch);
                let then_end = self.current_block();

                // Without an else, "false" goes straight to what follows.
                let if_false = self.start_block();
                self.end_block(before, Terminator::Branch { condition, if_true, if_false });
                let mut after = if_false;
                if let Some(else_branch) = else_branch {
                    self.stmt(else_branch);
                    let else_end = self.current_block();
                    after = self.start_block();
                    self.end_block(else_end, Terminator::Jump(after));
                }
                self.end_block(then_end, Terminator::Jump(after));
            }
            Stmt::While { condition, body } => {
                let before = self.current_block();

                // The condition gets its own block, because every turn of the
                // loop comes back to it.
                let test = self.start_block();
                let condition = self.expr(condition)?;
                let test_end = self.current_block();

                let if_true = self.start_block();
                self.stmt(body);
                let body_end = self.current_block();

                let after = self.start_block();
                self.end_block(before, Terminator::Jump(test));
                self.end_block(test_end, Terminator::Branch { condition, if_true, if_false: after });
                self.end_block(body_end, Terminator::Jump(test));
            }
            Stmt::Function(function) => {
                self.declare_local(&function.name);
                return Err(unsupported("functions", function.name.line));
            }
            Stmt::Return { keyword, .. } => {
                return Err(unsupported("'return'", keyword.line));
            }
        }
        Ok(())
    }

    // ── Expressions ───────────────────────────────────────────

    fn constant(&mut self, value: Constant) -> VReg {
        let dest = self.new_vreg();
        self.emit(Instr::Const { dest, value });
        dest
    }

    /// The variable that the resolver matched this name to.
    fn variable(&self, name: &Token, depth: Option<usize>) -> Result<Variable, String> {
        match depth {
            Some(depth) => {
                let scope = &self.scopes[self.scopes.len() - 1 - depth];
                Ok(scope[&name.lexeme].clone())
            }
            None if name.lexeme == "clock" => {
                Err(unsupported("the native function 'clock'", name.line))
            }
            None => Ok(Variable::Global { name: name.lexeme.clone() }),
        }
    }

    /// Emits the code that computes `expr`, and says where the result will be.
    fn expr(&mut self, expr: &Expr) -> Result<VReg, String> {
        match expr {
            Expr::Literal { value } => {
                let value = match value {
                    Literal::Number(n) => Constant::Number(*n),
                    Literal::Bool(b) => Constant::Bool(*b),
                    Literal::Nil => Constant::Nil,
                    Literal::String(s) => Constant::String(s.clone()),
                    Literal::Callable(_) => unreachable!("functions can't be written as literals"),
                };
                Ok(self.constant(value))
            }

            Expr::Grouping { expression } => self.expr(expression),

            Expr::Unary { operator, right } => {
                let operand = self.expr(right)?;
                let op = match operator.token_type {
                    TokenType::Minus => UnaryOp::Negate,
                    TokenType::Bang => UnaryOp::Not,
                    _ => unreachable!("not a unary operator: {operator}"),
                };
                let dest = self.new_vreg();
                self.emit(Instr::Unary { dest, op, operand });
                Ok(dest)
            }

            Expr::Binary { left, operator, right } => {
                let left = self.expr(left)?;
                let right = self.expr(right)?;
                let op = match operator.token_type {
                    TokenType::Plus => BinaryOp::Add,
                    TokenType::Minus => BinaryOp::Subtract,
                    TokenType::Star => BinaryOp::Multiply,
                    TokenType::Slash => BinaryOp::Divide,
                    TokenType::Less => BinaryOp::Less,
                    TokenType::LessEqual => BinaryOp::LessEqual,
                    TokenType::Greater => BinaryOp::Greater,
                    TokenType::GreaterEqual => BinaryOp::GreaterEqual,
                    TokenType::EqualEqual => BinaryOp::Equal,
                    TokenType::BangEqual => BinaryOp::NotEqual,
                    _ => unreachable!("not a binary operator: {operator}"),
                };
                let dest = self.new_vreg();
                self.emit(Instr::Binary { dest, op, left, right });
                Ok(dest)
            }

            Expr::Variable { name, depth } => {
                let from = self.variable(name, *depth)?;
                let dest = self.new_vreg();
                self.emit(Instr::Load { dest, from });
                Ok(dest)
            }

            Expr::Assign { name, value, depth } => {
                let value = self.expr(value)?;
                let to = self.variable(name, *depth)?;
                self.emit(Instr::Store { to, value });
                Ok(value)
            }

            // The right side may not run at all, so this is an `if`. Its result
            // comes from one of two blocks, and a virtual register can only be
            // written in one place. So the result goes through a variable.
            Expr::Logical { left, operator, right } => {
                let result = self.new_local(&operator.lexeme);
                let condition = self.expr(left)?;
                self.emit(Instr::Store { to: result.clone(), value: condition });
                let left_end = self.current_block();

                let right_start = self.start_block();
                let value = self.expr(right)?;
                self.emit(Instr::Store { to: result.clone(), value });
                let right_end = self.current_block();

                let after = self.start_block();
                let (if_true, if_false) = match operator.token_type {
                    TokenType::And => (right_start, after),
                    TokenType::Or => (after, right_start),
                    _ => unreachable!("not a logical operator: {operator}"),
                };
                self.end_block(left_end, Terminator::Branch { condition, if_true, if_false });
                self.end_block(right_end, Terminator::Jump(after));

                let dest = self.new_vreg();
                self.emit(Instr::Load { dest, from: result });
                Ok(dest)
            }

            Expr::Call { paren, .. } => Err(unsupported("calls", paren.line)),
        }
    }
}

fn unsupported(feature: &str, line: usize) -> String {
    format!("[line {line}] The compiler doesn't support {feature} yet.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;
    use crate::resolver::Resolver;
    use crate::scanner::Scanner;

    fn lower_source(source: &str) -> Result<Program, Vec<String>> {
        let mut parser = Parser::new(Scanner::new(source).scan_tokens());
        let mut statements = parser.parse();
        assert!(!parser.had_error, "Test source must parse");
        Resolver::resolve(&mut statements).expect("Test source must resolve");
        lower(&statements)
    }

    #[test]
    fn a_tree_becomes_a_list() {
        assert_eq!(
            lower_source("print (1 + 2) * -3;").unwrap().to_string(),
            "b0:
  v0 = const 1
  v1 = const 2
  v2 = add v0, v1
  v3 = const 3
  v4 = neg v3
  v5 = mul v2, v4
  print v5
  return
"
        );
    }

    #[test]
    fn an_unused_result_is_still_computed() {
        // `1 + nil;` has to fail at runtime, so it can't be dropped here.
        let program = lower_source("1 + nil;").unwrap();
        assert_eq!(program.blocks[0].instrs.len(), 3);
        assert_eq!(program.vreg_count, 3);
    }

    #[test]
    fn a_loop_becomes_blocks() {
        let source = "{ var i = 0; while (i < 3) i = i + 1; print i; }";
        assert_eq!(
            lower_source(source).unwrap().to_string(),
            "b0:
  v0 = const 0
  store i.0, v0
  jump b1
b1:
  v1 = load i.0
  v2 = const 3
  v3 = lt v1, v2
  branch v3, b2, b3
b2:
  v4 = load i.0
  v5 = const 1
  v6 = add v4, v5
  store i.0, v6
  jump b1
b3:
  v7 = load i.0
  print v7
  return
"
        );
    }

    #[test]
    fn a_string_stays_on_one_line() {
        let program = lower_source("print \"two\nlines\";").unwrap();
        assert_eq!(
            program.to_string(),
            "b0:\n  v0 = const \"two\\nlines\"\n  print v0\n  return\n"
        );
    }

    #[test]
    fn a_rejected_local_can_still_be_mentioned() {
        let source = "{ fun f() {}\nprint f;\nvar a = f();\nprint a; }";
        assert_eq!(
            lower_source(source).unwrap_err(),
            [
                "[line 1] The compiler doesn't support functions yet.",
                "[line 3] The compiler doesn't support calls yet.",
            ]
        );
    }

    #[test]
    fn unsupported_features_are_all_reported() {
        let source = "fun f() {}\nprint 1;\nif (true) { print f(); }\nprint clock;";
        assert_eq!(
            lower_source(source).unwrap_err(),
            [
                "[line 1] The compiler doesn't support functions yet.",
                "[line 3] The compiler doesn't support calls yet.",
                "[line 4] The compiler doesn't support the native function 'clock' yet.",
            ]
        );
    }
}
