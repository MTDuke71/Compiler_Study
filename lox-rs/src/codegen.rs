//! Turns IR into RISC-V assembly (RV64 with double-precision floating point).
//!
//! Every virtual register and every local variable gets its own 8-byte slot on
//! the stack. Globals have a fixed address instead. Each instruction loads its operands, works on them in real registers, and stores
//! its result. That is slow but simple; register allocation will improve it.
//!
//! `s1` holds the not-a-number tag for the whole program.

use std::collections::BTreeSet;
use std::fmt::Display;

use crate::ir::{
    BinaryOp, BlockId, Constant, Instr, Program, Terminator, UnaryOp, VReg, Variable,
};
use crate::nanbox::{FALSE, NIL, NOT_A_NUMBER_TAG, TRUE, UNDEFINED};

// Indexes into nanbox::TYPE_ERRORS.
const ONE_NUMBER: usize = 0;
const TWO_NUMBERS: usize = 1;
const NUMBERS_OR_STRINGS: usize = 2;

pub fn generate(program: &Program) -> String {
    let first_local = program.vreg_count * 8;
    let slots = first_local + program.local_count * 8;
    let mut codegen = Codegen {
        out: String::new(),
        first_local,
        saved_ra: slots,
        saved_s1: slots + 8,
        // The calling convention wants sp to be a multiple of 16.
        frame_size: (slots + 16).next_multiple_of(16),
        type_errors: BTreeSet::new(),
        globals: BTreeSet::new(),
    };
    codegen.program(program);
    codegen.out
}

struct Codegen {
    out: String,
    first_local: usize,
    saved_ra: usize,
    saved_s1: usize,
    frame_size: usize,
    /// The errors this program can raise. Each needs a place to jump to.
    type_errors: BTreeSet<usize>,
    /// The globals this program mentions. Each needs a place in memory.
    globals: BTreeSet<String>,
}

impl Codegen {
    fn program(&mut self, program: &Program) {
        self.line("    .text");
        self.line("    .globl lox_main");
        self.line("lox_main:");
        self.adjust_sp(-(self.frame_size as i64));
        self.stack_access("sd", "ra", self.saved_ra);
        self.stack_access("sd", "s1", self.saved_s1);
        self.op(format!("li s1, {NOT_A_NUMBER_TAG:#x}"));

        for (id, block) in program.blocks.iter().enumerate() {
            self.line(format!(".Lb{id}:"));
            for instr in &block.instrs {
                self.op(format!("# {instr}"));
                self.instr(instr);
            }
            self.op(format!("# {}", block.terminator));
            match block.terminator {
                Terminator::Jump(target) => self.jump(target, id),
                Terminator::Branch { condition, if_true, if_false } => {
                    self.load("t0", condition);
                    self.is_falsey();
                    self.op(format!("bnez t0, .L{if_false}"));
                    self.jump(if_true, id);
                }
                Terminator::Return => {
                    self.stack_access("ld", "s1", self.saved_s1);
                    self.stack_access("ld", "ra", self.saved_ra);
                    self.adjust_sp(self.frame_size as i64);
                    self.op("ret");
                }
            }
        }

        for error in std::mem::take(&mut self.type_errors) {
            self.line(format!(".Ltype_error_{error}:"));
            self.op(format!("li a0, {error}"));
            self.op("call lox_type_error");
        }
        for name in std::mem::take(&mut self.globals) {
            self.global(&name);
        }
    }

    /// Jumping to the block that comes next anyway takes no instruction.
    fn jump(&mut self, target: BlockId, current: usize) {
        if target.0 != current + 1 {
            self.op(format!("j .L{target}"));
        }
    }

    /// The code to stop with "Undefined variable", and the variable itself.
    /// The prefixes keep a global called `ra` or `main` from meaning something
    /// to the assembler or the linker.
    fn global(&mut self, name: &str) {
        self.line(format!(".Lundefined_{name}:"));
        self.op(format!("la a0, .Lname_{name}"));
        self.op(format!("li a1, {}", name.len()));
        self.op("call lox_undefined_variable");
        self.op(".section .rodata");
        self.line(format!(".Lname_{name}: .ascii \"{name}\""));
        self.op(".data");
        self.op(".balign 8");
        self.line(format!("lox_global_{name}: .quad {UNDEFINED:#x}"));
        self.op(".text");
    }

    fn instr(&mut self, instr: &Instr) {
        match instr {
            Instr::Const { dest, value } => {
                let bits = match value {
                    Constant::Number(n) => n.to_bits(),
                    Constant::Bool(true) => TRUE,
                    Constant::Bool(false) => FALSE,
                    Constant::Nil => NIL,
                };
                self.op(format!("li t0, {bits:#x}"));
                self.store("t0", *dest);
            }

            Instr::Unary { dest, op, operand } => {
                self.load("t0", *operand);
                match op {
                    UnaryOp::Negate => {
                        self.check_number("t0", ONE_NUMBER);
                        self.op("fmv.d.x ft0, t0");
                        self.op("fneg.d ft0, ft0");
                        self.op("fmv.x.d t0, ft0");
                    }
                    UnaryOp::Not => {
                        self.is_falsey();
                        self.flag_to_bool();
                    }
                }
                self.store("t0", *dest);
            }

            Instr::Binary { dest, op, left, right } => {
                match op {
                    BinaryOp::Add => {
                        self.load_numbers(*left, *right, NUMBERS_OR_STRINGS);
                        self.op("fadd.d ft0, ft0, ft1");
                        self.op("fmv.x.d t0, ft0");
                    }
                    BinaryOp::Subtract => self.arithmetic("fsub.d", *left, *right),
                    BinaryOp::Multiply => self.arithmetic("fmul.d", *left, *right),
                    BinaryOp::Divide => self.arithmetic("fdiv.d", *left, *right),
                    BinaryOp::Less => self.comparison("flt.d t0, ft0, ft1", *left, *right),
                    BinaryOp::LessEqual => self.comparison("fle.d t0, ft0, ft1", *left, *right),
                    // Swap the operands. `a > b` is `b < a`, but it is not
                    // `!(a <= b)`: with NaN, both comparisons are false.
                    BinaryOp::Greater => self.comparison("flt.d t0, ft1, ft0", *left, *right),
                    BinaryOp::GreaterEqual => self.comparison("fle.d t0, ft1, ft0", *left, *right),
                    BinaryOp::Equal | BinaryOp::NotEqual => {
                        self.load("a0", *left);
                        self.load("a1", *right);
                        self.op("call lox_equal");
                        self.op("mv t0, a0");
                        if *op == BinaryOp::NotEqual {
                            self.op("xori t0, t0, 1");
                        }
                        self.flag_to_bool();
                    }
                }
                self.store("t0", *dest);
            }

            Instr::Load { dest, from } => {
                match from {
                    Variable::Local { id, .. } => {
                        self.stack_access("ld", "t0", self.first_local + id * 8);
                    }
                    Variable::Global { name } => {
                        self.global_address(name);
                        self.op("ld t0, 0(t1)");
                        self.check_defined("t0", name);
                    }
                }
                self.store("t0", *dest);
            }

            Instr::Store { to, value } => {
                self.load("t0", *value);
                match to {
                    Variable::Local { id, .. } => {
                        self.stack_access("sd", "t0", self.first_local + id * 8);
                    }
                    Variable::Global { name } => {
                        self.global_address(name);
                        self.op("ld t2, 0(t1)");
                        self.check_defined("t2", name);
                        self.op("sd t0, 0(t1)");
                    }
                }
            }

            Instr::Define { global, value } => {
                self.load("t0", *value);
                self.global_address(global);
                self.op("sd t0, 0(t1)");
            }

            Instr::Print { value } => {
                self.load("a0", *value);
                self.op("call lox_print");
            }
        }
    }

    // ── Pieces shared by several instructions ─────────────────

    fn arithmetic(&mut self, instruction: &str, left: VReg, right: VReg) {
        self.load_numbers(left, right, TWO_NUMBERS);
        self.op(format!("{instruction} ft0, ft0, ft1"));
        self.op("fmv.x.d t0, ft0");
    }

    fn comparison(&mut self, instruction: &str, left: VReg, right: VReg) {
        self.load_numbers(left, right, TWO_NUMBERS);
        self.op(instruction);
        self.flag_to_bool();
    }

    /// Puts the operands in ft0 and ft1, after checking that they are numbers.
    fn load_numbers(&mut self, left: VReg, right: VReg, error: usize) {
        self.load("t0", left);
        self.load("t1", right);
        self.check_number("t0", error);
        self.check_number("t1", error);
        self.op("fmv.d.x ft0, t0");
        self.op("fmv.d.x ft1, t1");
    }

    fn check_number(&mut self, register: &str, error: usize) {
        self.op(format!("and t2, {register}, s1"));
        self.op(format!("beq t2, s1, .Ltype_error_{error}"));
        self.type_errors.insert(error);
    }

    /// Puts 1 in t0 if it held nil or false, and 0 if it held anything else.
    fn is_falsey(&mut self) {
        // nil and false are tag + 1 and tag + 2. Subtracting tag + 1 leaves
        // 0 or 1 for them, and for nothing else.
        self.op("sub t0, t0, s1");
        self.op("addi t0, t0, -1");
        self.op("sltiu t0, t0, 2");
    }

    fn global_address(&mut self, name: &str) {
        self.op(format!("la t1, lox_global_{name}"));
        self.globals.insert(name.to_string());
    }

    /// An undefined variable holds the bare tag, which is what s1 holds.
    fn check_defined(&mut self, register: &str, name: &str) {
        self.op(format!("beq {register}, s1, .Lundefined_{name}"));
    }

    /// Turns a 0 or 1 in t0 into Lox's false (tag + 2) or true (tag + 3).
    fn flag_to_bool(&mut self) {
        self.op("add t0, t0, s1");
        self.op("addi t0, t0, 2");
    }

    // ── The stack ─────────────────────────────────────────────

    fn load(&mut self, register: &str, from: VReg) {
        self.stack_access("ld", register, from.0 * 8);
    }

    fn store(&mut self, register: &str, to: VReg) {
        self.stack_access("sd", register, to.0 * 8);
    }

    /// An instruction only has room for offsets up to 2047.
    fn stack_access(&mut self, instruction: &str, register: &str, offset: usize) {
        if offset <= 2047 {
            self.op(format!("{instruction} {register}, {offset}(sp)"));
        } else {
            self.op(format!("li t6, {offset}"));
            self.op("add t6, sp, t6");
            self.op(format!("{instruction} {register}, 0(t6)"));
        }
    }

    fn adjust_sp(&mut self, amount: i64) {
        if (-2048..=2047).contains(&amount) {
            self.op(format!("addi sp, sp, {amount}"));
        } else {
            self.op(format!("li t6, {amount}"));
            self.op("add sp, sp, t6");
        }
    }

    // ── Output ────────────────────────────────────────────────

    fn op(&mut self, text: impl Display) {
        self.line(format!("    {text}"));
    }

    fn line(&mut self, text: impl Display) {
        self.out.push_str(&format!("{text}\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Block;

    #[test]
    fn the_frame_has_room_for_everything_and_stays_aligned() {
        // Running the program doesn't show this: QEMU accepts any sp, and
        // nothing important lies just outside lox_main's frame yet.
        let frame_sizes = [1, 2, 3, 4].map(|vreg_count| {
            let block = Block { instrs: vec![], terminator: Terminator::Return };
            let assembly = generate(&Program {
                blocks: vec![block],
                vreg_count,
                local_count: 1,
            });
            let (_, rest) = assembly.split_once("addi sp, sp, -").unwrap();
            rest.lines().next().unwrap().parse::<usize>().unwrap()
        });
        // 8 bytes each, 8 for the local, and 16 for ra and s1, rounded up to a
        // multiple of 16.
        assert_eq!(frame_sizes, [32, 48, 48, 64]);
    }
}
