//! Turns the tree into IR.

use crate::ast::{Expr, Stmt};
use crate::ir::{BinaryOp, Block, Constant, Instr, Program, Terminator, UnaryOp, VReg};
use crate::token::{Literal, TokenType};

/// Fails with one message for each statement that uses a part of Lox the
/// compiler doesn't support yet.
pub fn lower(statements: &[Stmt]) -> Result<Program, Vec<String>> {
    let mut lowerer = Lowerer { instrs: Vec::new(), vreg_count: 0 };
    let errors: Vec<String> = statements
        .iter()
        .filter_map(|stmt| lowerer.stmt(stmt).err())
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(Program {
        blocks: vec![Block {
            instrs: lowerer.instrs,
            terminator: Terminator::Return,
        }],
        vreg_count: lowerer.vreg_count,
    })
}

struct Lowerer {
    instrs: Vec<Instr>,
    vreg_count: usize,
}

impl Lowerer {
    fn new_vreg(&mut self) -> VReg {
        let vreg = VReg(self.vreg_count);
        self.vreg_count += 1;
        vreg
    }

    fn stmt(&mut self, stmt: &Stmt) -> Result<(), String> {
        match stmt {
            Stmt::Expression { expression } => {
                self.expr(expression)?;
                Ok(())
            }
            Stmt::Print { expression } => {
                let value = self.expr(expression)?;
                self.instrs.push(Instr::Print { value });
                Ok(())
            }
            Stmt::Var { name, .. } => Err(unsupported("variables", Some(name.line))),
            Stmt::Block { .. } => Err(unsupported("blocks", None)),
            Stmt::If { .. } => Err(unsupported("'if'", None)),
            Stmt::While { .. } => Err(unsupported("loops", None)),
            Stmt::Function(function) => {
                Err(unsupported("functions", Some(function.name.line)))
            }
            Stmt::Return { keyword, .. } => Err(unsupported("'return'", Some(keyword.line))),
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
                    Literal::String(_) => return Err(unsupported("strings", None)),
                    Literal::Callable(_) => unreachable!("functions can't be written as literals"),
                };
                let dest = self.new_vreg();
                self.instrs.push(Instr::Const { dest, value });
                Ok(dest)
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
                self.instrs.push(Instr::Unary { dest, op, operand });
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
                self.instrs.push(Instr::Binary { dest, op, left, right });
                Ok(dest)
            }

            Expr::Variable { name, .. } | Expr::Assign { name, .. } => {
                Err(unsupported("variables", Some(name.line)))
            }
            Expr::Logical { operator, .. } => {
                Err(unsupported("'and' and 'or'", Some(operator.line)))
            }
            Expr::Call { paren, .. } => Err(unsupported("calls", Some(paren.line))),
        }
    }
}

fn unsupported(feature: &str, line: Option<usize>) -> String {
    let place = line.map_or(String::new(), |line| format!("[line {line}] "));
    format!("{place}The compiler doesn't support {feature} yet.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;
    use crate::scanner::Scanner;

    fn lower_source(source: &str) -> Result<Program, Vec<String>> {
        let mut parser = Parser::new(Scanner::new(source).scan_tokens());
        let statements = parser.parse();
        assert!(!parser.had_error, "Test source must parse");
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
    fn unsupported_features_are_all_reported() {
        let errors = lower_source("var a = 1;\nprint 1;\nprint a;\nprint \"hi\";").unwrap_err();
        assert_eq!(
            errors,
            [
                "[line 1] The compiler doesn't support variables yet.",
                "[line 3] The compiler doesn't support variables yet.",
                "The compiler doesn't support strings yet.",
            ]
        );
    }
}
