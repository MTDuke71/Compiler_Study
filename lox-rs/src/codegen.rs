//! Turns IR into RISC-V assembly (RV64 with double-precision floating point).
//!
//! The allocator puts virtual registers in machine registers when it can.
//! Locals still get 8-byte stack slots. Globals have fixed addresses.
//!
//! Lox functions follow the standard RISC-V calling convention, so they can be
//! mixed with functions of the runtime. A stack frame, from `sp` upward:
//!
//! ```text
//! arguments for calls that need more than eight
//! spills (all virtual registers with --stack)
//! locals, starting with the parameters
//! saved registers
//! ```
//!
//! Two registers keep the same value for the whole program. Every function has
//! to leave them alone, and that includes the runtime's:
//! - `s1` holds the not-a-number tag
//! - `s2` holds the lowest address the stack may reach

use std::collections::BTreeSet;
use std::fmt::Display;

use crate::ir::{
    BinaryOp, BlockId, Constant, Function, FunctionRef, Instr, Program, Terminator, UnaryOp, VReg,
    Variable,
};
use crate::nanbox::{
    ADDRESS_BITS, FALSE, FUNCTION_TAG, NIL, NOT_A_NUMBER_TAG, ONE_NUMBER, STRING_TAG, TRUE,
    TWO_NUMBERS, UNDEFINED,
};
use crate::regalloc::{Allocation, Location};

/// Linux normally gives a program 8 MB of stack. The rest is for the runtime.
const STACK_SIZE: usize = 7 << 20;

/// Arguments after these go on the stack.
const ARGUMENT_REGISTERS: usize = 8;

pub fn generate(program: &Program) -> String {
    generate_with(program, Mode::LinearScan)
}

#[derive(Clone, Copy)]
pub enum Mode {
    LinearScan,
    Stack,
}

pub fn generate_with(program: &Program, mode: Mode) -> String {
    let mut codegen = Codegen {
        out: String::new(),
        mode,
        frame: Frame::default(),
        slow_paths: Vec::new(),
        type_errors: BTreeSet::new(),
        globals: BTreeSet::new(),
        strings: Vec::new(),
    };
    codegen.program(program);
    codegen.out
}

/// Where things are in the stack frame of one function, measured from `sp`.
#[derive(Default)]
struct Frame {
    locations: Vec<Location>,
    first_spill: usize,
    first_local: usize,
    first_saved: usize,
    size: usize,
    /// Only the main program changes s1 and s2, so only it has to put back
    /// what they held before.
    saved_registers: Vec<&'static str>,
    /// Added to every label, because each function has a block 0.
    suffix: String,
}

impl Frame {
    fn new(id: usize, function: &Function, mode: Mode) -> Self {
        let allocation = match mode {
            Mode::LinearScan => Allocation::linear_scan(function),
            Mode::Stack => Allocation::stack_only(function.vreg_count),
        };
        let most_arguments = function
            .blocks
            .iter()
            .flat_map(|block| &block.instrs)
            .map(|instr| match instr {
                Instr::Call { arguments, .. } => arguments.len(),
                _ => 0,
            })
            .max()
            .unwrap_or(0);

        let first_spill = most_arguments.saturating_sub(ARGUMENT_REGISTERS) * 8;
        let first_local = first_spill + allocation.slots * 8;
        let first_saved = first_local + function.local_count * 8;
        let mut saved_registers = if id == 0 { vec!["ra", "s1", "s2"] } else { vec!["ra"] };
        saved_registers.extend_from_slice(allocation.saved);
        Frame {
            locations: allocation.locations,
            first_spill,
            first_local,
            first_saved,
            // The calling convention wants sp to be a multiple of 16.
            size: (first_saved + saved_registers.len() * 8).next_multiple_of(16),
            saved_registers,
            suffix: if id == 0 { String::new() } else { format!("_{id}_{}", function.name) },
        }
    }
}

/// Code for a rare case, written after the function so that the normal path
/// doesn't have to jump around it.
enum SlowPath {
    /// A `+` whose operands aren't numbers. `VReg` is where the result goes.
    NotNumbers(VReg),
    NotCallable { call: VReg, line: usize },
    WrongCount { call: VReg, line: usize, count: usize },
}

struct Codegen {
    out: String,
    mode: Mode,
    /// The function being generated.
    frame: Frame,
    slow_paths: Vec<SlowPath>,
    /// The errors this program can raise. Each needs a place to jump to.
    type_errors: BTreeSet<usize>,
    /// The globals this program mentions. Each needs a place in memory.
    globals: BTreeSet<String>,
    /// The string literals, each only once. They are part of the program file.
    strings: Vec<String>,
}

impl Codegen {
    fn program(&mut self, program: &Program) {
        self.op(".text");
        self.op(".globl lox_main");
        for (id, function) in program.functions.iter().enumerate() {
            self.function(id, function);
        }

        if program.functions.len() > 1 {
            self.line(".Lstack_overflow:");
            self.op("mv sp, s2"); // the frame may have been far too big
            self.op("call lox_stack_overflow");
        }
        for error in std::mem::take(&mut self.type_errors) {
            self.line(format!(".Ltype_error_{error}:"));
            self.op(format!("li a0, {error}"));
            self.op("call lox_type_error");
        }
        for name in std::mem::take(&mut self.globals) {
            self.global(&name);
        }
        for (id, text) in std::mem::take(&mut self.strings).iter().enumerate() {
            self.string(id, text);
        }
        for (id, function) in program.functions.iter().enumerate().skip(1) {
            self.description(id, function);
        }
    }

    // ── Functions ─────────────────────────────────────────────

    fn function(&mut self, id: usize, function: &Function) {
        self.frame = Frame::new(id, function, self.mode);
        if id == 0 {
            self.line("lox_main:");
        } else {
            self.line(format!("lox_function{}:", self.frame.suffix));
        }
        self.set_up_frame(id, function);

        for (id, block) in function.blocks.iter().enumerate() {
            self.label("b", id);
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
                    let if_false = self.label_name("", if_false);
                    self.op(format!("bnez t0, {if_false}"));
                    self.jump(if_true, id);
                }
                Terminator::Return(value) => {
                    if let Some(value) = value {
                        self.load("a0", value);
                    }
                    self.tear_down_frame();
                }
            }
        }

        for slow_path in std::mem::take(&mut self.slow_paths) {
            self.slow_path(slow_path);
        }
    }

    fn set_up_frame(&mut self, id: usize, function: &Function) {
        self.adjust_sp(-(self.frame.size as i64));
        if id > 0 {
            // Before anything is stored in the new frame.
            self.op("bltu sp, s2, .Lstack_overflow");
        }
        self.access_saved_registers("sd");
        if id == 0 {
            self.op(format!("li s1, {NOT_A_NUMBER_TAG:#x}"));
            self.op(format!("li s2, -{STACK_SIZE}"));
            self.op("add s2, sp, s2");
        }

        // The parameters are ordinary locals, so they need to be in memory.
        for parameter in 0..function.parameter_count {
            let slot = self.frame.first_local + parameter * 8;
            if parameter < ARGUMENT_REGISTERS {
                self.stack_access("sd", &format!("a{parameter}"), slot);
            } else {
                // At the start of the caller's frame, which is where ours ends.
                let on_stack = (parameter - ARGUMENT_REGISTERS) * 8;
                self.stack_access("ld", "t0", self.frame.size + on_stack);
                self.stack_access("sd", "t0", slot);
            }
        }
    }

    fn tear_down_frame(&mut self) {
        self.access_saved_registers("ld");
        self.adjust_sp(self.frame.size as i64);
        self.op("ret");
    }

    fn access_saved_registers(&mut self, instruction: &str) {
        for i in 0..self.frame.saved_registers.len() {
            let register = self.frame.saved_registers[i];
            self.stack_access(instruction, register, self.frame.first_saved + i * 8);
        }
    }

    fn call(&mut self, dest: VReg, callee: VReg, arguments: &[VReg], line: usize) {
        self.load("t0", callee);
        self.op(format!("srli t1, t0, {ADDRESS_BITS}"));
        self.op(format!("li t2, {:#x}", FUNCTION_TAG >> ADDRESS_BITS));
        let not_callable = self.label_name("not_callable_", dest);
        self.op(format!("bne t1, t2, {not_callable}"));
        self.slow_paths.push(SlowPath::NotCallable { call: dest, line });

        // Remove the tag, and follow the address to the function's description.
        self.op(format!("slli t0, t0, {}", 64 - ADDRESS_BITS));
        self.op(format!("srli t0, t0, {}", 64 - ADDRESS_BITS));
        self.op("ld t0, 0(t0)");

        let count = arguments.len();
        self.op("ld t1, 8(t0)");
        self.op(format!("li t2, {count}"));
        let wrong_count = self.label_name("wrong_count_", dest);
        self.op(format!("bne t1, t2, {wrong_count}"));
        self.slow_paths.push(SlowPath::WrongCount { call: dest, line, count });

        for (i, &argument) in arguments.iter().enumerate() {
            if i < ARGUMENT_REGISTERS {
                self.load(&format!("a{i}"), argument);
            } else {
                self.load("t1", argument);
                self.stack_access("sd", "t1", (i - ARGUMENT_REGISTERS) * 8);
            }
        }
        self.op("ld t0, 0(t0)");
        self.op("jalr t0");
        self.store("a0", dest);
    }

    fn slow_path(&mut self, slow_path: SlowPath) {
        match slow_path {
            SlowPath::NotNumbers(dest) => {
                self.label("not_numbers_", dest);
                self.op("mv a0, t0");
                self.op("mv a1, t1");
                self.op("call lox_concat");
                self.op("mv t0, a0");
                let added = self.label_name("added_", dest);
                self.op(format!("j {added}"));
            }
            SlowPath::NotCallable { call, line } => {
                self.label("not_callable_", call);
                self.op(format!("li a0, {line}"));
                self.op("call lox_not_callable");
            }
            SlowPath::WrongCount { call, line, count } => {
                self.label("wrong_count_", call);
                self.op(format!("li a0, {line}"));
                self.op("mv a1, t1");
                self.op(format!("li a2, {count}"));
                self.op("call lox_wrong_argument_count");
            }
        }
    }

    /// What the runtime and callers need to know about a function, laid out as
    /// `nanbox.rs` describes.
    fn description(&mut self, id: usize, function: &Function) {
        let text = format!("<fn {}>", function.name);
        self.op(".section .rodata");
        self.op(".balign 8");
        self.line(format!(".Ldescription_{id}:"));
        self.op(format!(".quad lox_function_{id}_{}", function.name));
        self.op(format!(".quad {}", function.parameter_count));
        self.string_object(&text);
        self.op(".text");
    }

    // ── Labels ────────────────────────────────────────────────

    /// A label inside the current function.
    fn label_name(&self, kind: &str, number: impl Display) -> String {
        format!(".L{kind}{number}{}", self.frame.suffix)
    }

    fn label(&mut self, kind: &str, number: impl Display) {
        let name = self.label_name(kind, number);
        self.line(format!("{name}:"));
    }

    /// Jumping to the block that comes next anyway takes no instruction.
    fn jump(&mut self, target: BlockId, current: usize) {
        if target.0 != current + 1 {
            let target = self.label_name("", target);
            self.op(format!("j {target}"));
        }
    }

    // ── Data ──────────────────────────────────────────────────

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
        if name == "clock" {
            // The only global that exists before the program starts.
            self.line(format!("lox_global_clock: .quad lox_clock + {FUNCTION_TAG:#x}"));
        } else {
            self.line(format!("lox_global_{name}: .quad {UNDEFINED:#x}"));
        }
        self.op(".text");
    }

    /// A string literal, laid out as `nanbox.rs` describes.
    fn string(&mut self, id: usize, text: &str) {
        self.op(".section .rodata");
        self.op(".balign 8");
        self.line(format!(".Lstring_{id}:"));
        self.string_object(text);
        self.op(".text");
    }

    fn string_object(&mut self, text: &str) {
        self.op(format!(".quad {}", text.len()));
        self.op(format!(".ascii \"{}\"", escape(text)));
    }

    // ── Instructions ──────────────────────────────────────────

    fn instr(&mut self, instr: &Instr) {
        match instr {
            Instr::Const { dest, value } => {
                let dst = self.destination(*dest);
                match value {
                    Constant::Number(n) => self.op(format!("li {dst}, {:#x}", n.to_bits())),
                    Constant::Bool(true) => self.op(format!("li {dst}, {TRUE:#x}")),
                    Constant::Bool(false) => self.op(format!("li {dst}, {FALSE:#x}")),
                    Constant::Nil => self.op(format!("li {dst}, {NIL:#x}")),
                    Constant::String(text) => {
                        let id = self.string_id(text);
                        self.op(format!("la {dst}, .Lstring_{id}"));
                        self.op(format!("li t1, {STRING_TAG:#x}"));
                        self.op(format!("or {dst}, {dst}, t1"));
                    }
                }
                self.store(dst, *dest);
            }

            Instr::Unary { dest, op, operand } => {
                self.load("t0", *operand);
                match op {
                    UnaryOp::Negate => {
                        let error = self.type_error(ONE_NUMBER);
                        self.check_number("t0", &error);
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
                    // Numbers are added here. Anything else is left to the
                    // runtime, which returns to `added` or stops the program.
                    BinaryOp::Add => {
                        let not_numbers = self.label_name("not_numbers_", dest);
                        self.load_numbers(*left, *right, &not_numbers);
                        self.op("fadd.d ft0, ft0, ft1");
                        self.op("fmv.x.d t0, ft0");
                        self.label("added_", dest);
                        self.slow_paths.push(SlowPath::NotNumbers(*dest));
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
                let dst = self.destination(*dest);
                match from {
                    Variable::Local { id, .. } => {
                        self.stack_access("ld", dst, self.frame.first_local + id * 8);
                    }
                    Variable::Global { name } => {
                        self.global_address(name);
                        self.op(format!("ld {dst}, 0(t1)"));
                        self.check_defined(dst, name);
                    }
                }
                self.store(dst, *dest);
            }

            Instr::Store { to, value } => {
                self.load("t0", *value);
                match to {
                    Variable::Local { id, .. } => {
                        self.stack_access("sd", "t0", self.frame.first_local + id * 8);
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

            Instr::Function { dest, function: FunctionRef { id, .. } } => {
                self.op(format!("la a0, .Ldescription_{id}"));
                self.op("call lox_new_function");
                self.store("a0", *dest);
            }

            Instr::Call { dest, callee, arguments, line } => {
                self.call(*dest, *callee, arguments, *line);
            }
        }
    }

    // ── Pieces shared by several instructions ─────────────────

    fn arithmetic(&mut self, instruction: &str, left: VReg, right: VReg) {
        let error = self.type_error(TWO_NUMBERS);
        self.load_numbers(left, right, &error);
        self.op(format!("{instruction} ft0, ft0, ft1"));
        self.op("fmv.x.d t0, ft0");
    }

    fn comparison(&mut self, instruction: &str, left: VReg, right: VReg) {
        let error = self.type_error(TWO_NUMBERS);
        self.load_numbers(left, right, &error);
        self.op(instruction);
        self.flag_to_bool();
    }

    /// Puts the operands in ft0 and ft1. If one isn't a number, jumps to
    /// `otherwise` with the operands in t0 and t1.
    fn load_numbers(&mut self, left: VReg, right: VReg, otherwise: &str) {
        self.load("t0", left);
        self.load("t1", right);
        self.check_number("t0", otherwise);
        self.check_number("t1", otherwise);
        self.op("fmv.d.x ft0, t0");
        self.op("fmv.d.x ft1, t1");
    }

    fn check_number(&mut self, register: &str, otherwise: &str) {
        self.op(format!("and t2, {register}, s1"));
        self.op(format!("beq t2, s1, {otherwise}"));
    }

    /// Where to jump to stop with this error.
    fn type_error(&mut self, error: usize) -> String {
        self.type_errors.insert(error);
        format!(".Ltype_error_{error}")
    }

    fn string_id(&mut self, text: &str) -> usize {
        self.strings.iter().position(|s| s == text).unwrap_or_else(|| {
            self.strings.push(text.to_string());
            self.strings.len() - 1
        })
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

    // ── Virtual registers and the stack ───────────────────────

    /// Constants and loads can write directly into their final register.
    /// For a spill, use t0 and let store() write the slot.
    fn destination(&self, to: VReg) -> &'static str {
        match self.frame.locations[to.0] {
            Location::Register(dst) => dst,
            _ => "t0",
        }
    }

    fn load(&mut self, register: &str, from: VReg) {
        match self.frame.locations[from.0] {
            Location::Register(src) => self.op(format!("mv {register}, {src}")),
            Location::Slot(i) => self.stack_access("ld", register, self.frame.first_spill + i * 8),
            Location::Discard => unreachable!("read of discarded {from}"),
        }
    }

    fn store(&mut self, register: &str, to: VReg) {
        match self.frame.locations[to.0] {
            Location::Register(dst) if dst != register => self.op(format!("mv {dst}, {register}")),
            Location::Slot(i) => self.stack_access("sd", register, self.frame.first_spill + i * 8),
            Location::Register(_) | Location::Discard => {}
        }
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

/// For use between quotes in assembly. Anything that could mean something there
/// becomes a backslash and three octal digits.
fn escape(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b' '..=b'~' if byte != b'"' && byte != b'\\' => char::from(byte).to_string(),
            _ => format!("\\{byte:03o}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Block;

    fn main_program(instrs: Vec<Instr>, vreg_count: usize, local_count: usize) -> Program {
        let blocks = vec![Block { instrs, terminator: Terminator::Return(None) }];
        let name = "main".to_string();
        Program {
            functions: vec![Function { name, parameter_count: 0, blocks, vreg_count, local_count }],
        }
    }

    #[test]
    fn add_needs_no_temporary_stack_slots() {
        let program = main_program(
            vec![
                Instr::Const { dest: VReg(0), value: Constant::Number(1.0) },
                Instr::Const { dest: VReg(1), value: Constant::Number(2.0) },
                Instr::Binary { dest: VReg(2), op: BinaryOp::Add, left: VReg(0), right: VReg(1) },
                Instr::Print { value: VReg(2) },
            ],
            3,
            0,
        );
        let stack = generate_with(&program, Mode::Stack);
        assert_eq!(stack.matches("(sp)").count(), 12);
        let assembly = generate(&program);
        // Only ra, s1 and s2 are saved and restored.
        assert_eq!(assembly.matches("(sp)").count(), 6);
        assert!(assembly.contains("addi sp, sp, -32"));
    }

    #[test]
    fn the_frame_has_room_for_everything_and_stays_aligned() {
        // Running the program doesn't show this: QEMU accepts any sp.
        let frame_sizes = [1, 2, 3, 4].map(|vreg_count| {
            let program = main_program(vec![], vreg_count, 1);
            [0, 1].map(|id| Frame::new(id, &program.functions[0], Mode::Stack).size)
        });
        // 8 bytes each, 8 for the local, 24 for the main program's saved
        // registers or 8 for another function's, rounded up to a multiple of 16.
        assert_eq!(frame_sizes, [[48, 32], [48, 32], [64, 48], [64, 48]]);
    }

    #[test]
    fn the_frame_has_room_for_arguments_on_the_stack() {
        let first_spills = [0, 8, 9, 20].map(|count| {
            let mut instrs: Vec<_> = (0..=count)
                .map(|i| Instr::Const { dest: VReg(i), value: Constant::Nil })
                .collect();
            instrs.push(Instr::Call {
                dest: VReg(count + 1),
                callee: VReg(0),
                arguments: (1..=count).map(VReg).collect(),
                line: 1,
            });
            let program = main_program(instrs, count + 2, 1);
            let frame = Frame::new(0, &program.functions[0], Mode::LinearScan);
            if count == 20 {
                // 12 outgoing stack arguments, 9 spills, 1 local, 12 saved registers.
                assert_eq!(frame.first_local, (12 + 9) * 8);
                assert_eq!(frame.size, (12 + 9 + 1 + 12) * 8);
            }
            frame.first_spill
        });
        assert_eq!(first_spills, [0, 0, 8, 96]);
    }

    #[test]
    fn equal_literals_share_one_object() {
        let literal = |id, text: &str| Instr::Const {
            dest: VReg(id),
            value: Constant::String(text.to_string()),
        };
        let program = main_program(vec![literal(0, "a"), literal(1, "b"), literal(2, "a")], 3, 0);
        let assembly = generate(&program);
        assert_eq!(assembly.matches(".ascii \"a\"").count(), 1);
        assert_eq!(assembly.matches("la t0, .Lstring_0").count(), 2);
    }
}
