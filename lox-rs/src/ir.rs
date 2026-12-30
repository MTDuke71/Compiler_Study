//! The compiler's intermediate representation: three-address instructions,
//! grouped into basic blocks.

use std::fmt;

/// A virtual register. There are as many as the program needs, and each one is
/// written by exactly one instruction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VReg(pub usize);

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Number(f64),
    String(String),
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

/// A variable is a place in memory. Unlike a virtual register, it can be
/// written any number of times.
#[derive(Debug, Clone, PartialEq)]
pub enum Variable {
    /// The number tells variables with the same name apart.
    Local { id: usize, name: String },
    Global { name: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    Const { dest: VReg, value: Constant },
    Unary { dest: VReg, op: UnaryOp, operand: VReg },
    Binary { dest: VReg, op: BinaryOp, left: VReg, right: VReg },
    /// Fails if the variable is a global that isn't defined yet.
    Load { dest: VReg, from: Variable },
    /// Fails in the same case.
    Store { to: Variable, value: VReg },
    /// What `var` does to a global. Never fails.
    Define { global: String, value: VReg },
    Print { value: VReg },
}

/// A position in `Program::blocks`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockId(pub usize);

/// How a block ends: which block runs next?
#[derive(Debug, Clone, PartialEq)]
pub enum Terminator {
    Jump(BlockId),
    Branch { condition: VReg, if_true: BlockId, if_false: BlockId },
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
    pub local_count: usize,
}

// ── Printing ──────────────────────────────────────────────────

impl fmt::Display for VReg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}", self.0)
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "b{}", self.0)
    }
}

impl fmt::Display for Variable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Variable::Local { id, name } => write!(f, "{name}.{id}"),
            Variable::Global { name } => write!(f, "@{name}"),
        }
    }
}

impl fmt::Display for Constant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Constant::Number(n) => write!(f, "{n}"),
            // Escaped, because it has to stay on one line.
            Constant::String(s) => write!(f, "{s:?}"),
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
            Instr::Load { dest, from } => write!(f, "{dest} = load {from}"),
            Instr::Store { to, value } => write!(f, "store {to}, {value}"),
            Instr::Define { global, value } => write!(f, "define @{global}, {value}"),
            Instr::Print { value } => write!(f, "print {value}"),
        }
    }
}

impl fmt::Display for Terminator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Terminator::Jump(target) => write!(f, "jump {target}"),
            Terminator::Branch { condition, if_true, if_false } => {
                write!(f, "branch {condition}, {if_true}, {if_false}")
            }
            Terminator::Return => write!(f, "return"),
        }
    }
}

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (id, block) in self.blocks.iter().enumerate() {
            writeln!(f, "{}:", BlockId(id))?;
            for instr in &block.instrs {
                writeln!(f, "  {instr}")?;
            }
            writeln!(f, "  {}", block.terminator)?;
        }
        Ok(())
    }
}
