//! Linear scan for the virtual registers of one Lox function.
//!
//! Lowering numbers values in definition order. A value can span several
//! blocks (think of the left operand in `1 + (a or b)`), but only variables
//! carry state around a loop. That lets us use the last use in source order.
//! Moving definitions out of loops would require loop-aware liveness first.

use crate::ir::{BinaryOp, Function, Instr, Terminator, VReg};

// t0-t2 and t6 are scratch registers in codegen. s1 and s2 belong to main.
const REGISTERS: [&str; 12] =
    ["t3", "t4", "t5", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11"];
const FIRST_SAVED: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Location {
    Register(&'static str),
    Slot(usize),
    // Still execute the instruction. It might call a function or raise an error.
    Discard,
}

pub(crate) struct Allocation {
    pub locations: Vec<Location>,
    pub slots: usize,
    pub saved: &'static [&'static str],
}

impl Allocation {
    /// The original layout, for comparing the two versions of the assembly.
    pub fn stack_only(count: usize) -> Self {
        Self { locations: (0..count).map(Location::Slot).collect(), slots: count, saved: &[] }
    }

    pub fn linear_scan(function: &Function) -> Self {
        let intervals = live_intervals(function);
        let mut locations = vec![Location::Discard; function.vreg_count];
        let mut slots = 0;
        let mut saved_end = FIRST_SAVED;
        // For each physical register, who occupies it and until when?
        // Positions start at 1, so an end of 0 means free.
        let mut active = [(0, 0); REGISTERS.len()];

        for (id, interval) in intervals.iter().enumerate() {
            if interval.end == 0 {
                continue; // Unused result, or a block removed after a return.
            }
            let first = if interval.crosses_call { FIRST_SAVED } else { 0 };
            let eligible = first..REGISTERS.len();
            // Inputs are read before the result is written. A last use at
            // this very instruction frees the register for the result.
            let free = eligible.clone().find(|&r| active[r].1 <= interval.start);
            let reg = match free {
                Some(r) => r,
                None => {
                    // Spill whichever value ends last, possibly the new one.
                    // No assembly exists yet, so we can change our mind about
                    // an older value for its entire lifetime.
                    let r = eligible.max_by_key(|&r| active[r].1).unwrap();
                    let (old, end) = active[r];
                    let slot = Location::Slot(slots);
                    slots += 1;
                    if end <= interval.end {
                        locations[id] = slot;
                        continue;
                    }
                    locations[old] = slot;
                    r
                }
            };
            active[reg] = (id, interval.end);
            locations[id] = Location::Register(REGISTERS[reg]);
            saved_end = saved_end.max(reg + 1);
        }
        Self { locations, slots, saved: &REGISTERS[FIRST_SAVED..saved_end] }
    }
}

#[derive(Clone, Copy, Default)]
struct Interval {
    start: usize,
    end: usize,
    crosses_call: bool,
}

impl Interval {
    fn read(&mut self, position: usize, last_call: usize) {
        self.end = position;
        self.crosses_call = self.start < last_call;
    }
}

fn live_intervals(function: &Function) -> Vec<Interval> {
    let mut intervals = vec![Interval::default(); function.vreg_count];
    let mut position = 0;
    let mut last_call = 0;
    for block in &function.blocks {
        for instr in &block.instrs {
            position += 1;
            let mut read = |v: VReg| intervals[v.0].read(position, last_call);
            // A call happens after its arguments are read and before its
            // result is written. Only values needed on BOTH sides must survive.
            let (dest, calls) = match instr {
                Instr::Const { dest, .. } | Instr::Load { dest, .. } => (Some(dest), false),
                Instr::Function { dest, .. } => (Some(dest), true), // lox_new_function
                Instr::Unary { dest, operand, .. } => {
                    read(*operand);
                    (Some(dest), false)
                }
                Instr::Binary { dest, left, right, op } => {
                    read(*left);
                    read(*right);
                    // Even + may call lox_concat. Error paths never return.
                    let calls = matches!(op, BinaryOp::Add | BinaryOp::Equal | BinaryOp::NotEqual);
                    (Some(dest), calls)
                }
                Instr::Store { value, .. }
                | Instr::Define { value, .. }
                | Instr::Print { value } => {
                    read(*value);
                    (None, matches!(instr, Instr::Print { .. }))
                }
                Instr::Call { dest, callee, arguments, .. } => {
                    read(*callee);
                    for &argument in arguments {
                        read(argument);
                    }
                    (Some(dest), true)
                }
            };
            if let Some(dest) = dest {
                intervals[dest.0].start = position;
            }
            if calls {
                last_call = position;
            }
        }
        position += 1;
        match block.terminator {
            Terminator::Branch { condition: v, .. } | Terminator::Return(Some(v)) => {
                intervals[v.0].read(position, last_call);
            }
            Terminator::Jump(_) | Terminator::Return(None) => {}
        }
    }
    intervals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Block, Constant};
    use Location::{Discard, Register, Slot};

    fn constant(id: usize) -> Instr {
        Instr::Const { dest: VReg(id), value: Constant::Number(id as f64) }
    }

    fn allocate(count: usize, instrs: Vec<Instr>, terminator: Terminator) -> Allocation {
        Allocation::linear_scan(&Function {
            name: "test".into(),
            parameter_count: 0,
            local_count: 0,
            vreg_count: count,
            blocks: vec![Block { instrs, terminator }],
        })
    }

    #[test]
    fn only_the_value_live_across_a_call_needs_a_saved_register() {
        let call =
            Instr::Call { dest: VReg(3), callee: VReg(1), arguments: vec![VReg(2)], line: 1 };
        let add = Instr::Binary { dest: VReg(4), op: BinaryOp::Add, left: VReg(0), right: VReg(3) };
        let allocation = allocate(
            5,
            vec![constant(0), constant(1), constant(2), call, add],
            Terminator::Return(Some(VReg(4))),
        );
        assert_eq!(allocation.saved, &["s3"]);
        assert_eq!(
            allocation.locations,
            [Register("s3"), Register("t3"), Register("t4"), Register("t3"), Register("t3"),]
        );
    }

    #[test]
    fn runtime_calls_count_even_when_their_result_is_unused() {
        for op in [BinaryOp::Add, BinaryOp::Equal, BinaryOp::NotEqual, BinaryOp::Subtract] {
            let binary = Instr::Binary { dest: VReg(3), op, left: VReg(1), right: VReg(2) };
            let allocation = allocate(
                4,
                vec![constant(0), constant(1), constant(2), binary],
                Terminator::Return(Some(VReg(0))),
            );
            let expected = if op == BinaryOp::Subtract { "t3" } else { "s3" };
            assert_eq!(allocation.locations[0], Register(expected), "{op}");
            assert_eq!(allocation.locations[3], Discard);
        }
    }

    #[test]
    fn spill_the_longest_interval_even_if_it_already_had_a_register() {
        // v0..v11 must reach the call. v12 is needed sooner, so evict
        // one of them. v13 is needed at the call, so spill v13 itself.
        let mut instrs: Vec<_> = (0..14).map(constant).collect();
        instrs.push(Instr::Unary {
            dest: VReg(14),
            op: crate::ir::UnaryOp::Not,
            operand: VReg(12),
        });
        instrs.push(Instr::Call {
            dest: VReg(15),
            callee: VReg(0),
            arguments: (1..12).chain([13, 14]).map(VReg).collect(),
            line: 1,
        });
        let allocation = allocate(16, instrs, Terminator::Return(None));
        assert!(allocation.locations[..12].contains(&Slot(0)));
        assert!(matches!(allocation.locations[12], Register(_)));
        assert_eq!(allocation.locations[13], Slot(1));
        assert_eq!(allocation.slots, 2);
    }
}
