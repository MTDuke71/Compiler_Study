//! The compiler's intermediate representation: three-address instructions,
//! grouped into basic blocks.

use std::fmt;

/// A virtual register. There are as many as the program needs, and each one is
/// written by exactly one instruction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VReg(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Constant {
    Number(f64),
    Bool(bool),
    Nil,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    Const { dest: VReg, value: Constant },
    Unary { dest: VReg, op: UnaryOp, operand: VReg },
    Binary { dest: VReg, op: BinaryOp, left: VReg, right: VReg },
    Print { value: VReg },
}

/// How a block ends. Jumps and branches will join this when `if` and `while` do.
#[derive(Debug, Clone, PartialEq)]
pub enum Terminator {
    Return,
}

/// Instructions that always run together, from first to last.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub instrs: Vec<Instr>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Execution starts at the first block.
    pub blocks: Vec<Block>,
    pub vreg_count: usize,
}

// ── Printing ──────────────────────────────────────────────────

impl fmt::Display for VReg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}", self.0)
    }
}

impl fmt::Display for Constant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Constant::Number(n) => write!(f, "{n}"),
            Constant::Bool(b) => write!(f, "{b}"),
            Constant::Nil => write!(f, "nil"),
        }
    }
}

impl fmt::Display for UnaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            UnaryOp::Negate => "neg",
            UnaryOp::Not => "not",
        })
    }
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BinaryOp::Add => "add",
            BinaryOp::Subtract => "sub",
            BinaryOp::Multiply => "mul",
            BinaryOp::Divide => "div",
            BinaryOp::Less => "lt",
            BinaryOp::LessEqual => "le",
            BinaryOp::Greater => "gt",
            BinaryOp::GreaterEqual => "ge",
            BinaryOp::Equal => "eq",
            BinaryOp::NotEqual => "ne",
        })
    }
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Instr::Const { dest, value } => write!(f, "{dest} = const {value}"),
            Instr::Unary { dest, op, operand } => write!(f, "{dest} = {op} {operand}"),
            Instr::Binary { dest, op, left, right } => {
                write!(f, "{dest} = {op} {left}, {right}")
            }
            Instr::Print { value } => write!(f, "print {value}"),
        }
    }
}

impl fmt::Display for Terminator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Terminator::Return => write!(f, "return"),
        }
    }
}

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (id, block) in self.blocks.iter().enumerate() {
            writeln!(f, "b{id}:")?;
            for instr in &block.instrs {
                writeln!(f, "  {instr}")?;
            }
            writeln!(f, "  {}", block.terminator)?;
        }
        Ok(())
    }
}
