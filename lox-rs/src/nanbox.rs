//! How a Lox value looks in 64 bits while a compiled program runs.
//!
//! A number is stored as an ordinary double. The other values use bit patterns
//! that no calculation produces: a quiet NaN with one extra bit set.
//!
//! Both the compiler and the runtime include this file, so they can't disagree.

/// If all of these bits are set, the value is not a number.
pub const NOT_A_NUMBER_TAG: u64 = 0x7ffc_0000_0000_0000;

/// What a global variable holds until its `var` has run. The tag on its own,
/// so that the check needs no extra register. No Lox program ever sees it.
pub const UNDEFINED: u64 = NOT_A_NUMBER_TAG;

// The generated code relies on these being the tag plus 1, 2 and 3.
pub const NIL: u64 = NOT_A_NUMBER_TAG + 1;
pub const FALSE: u64 = NOT_A_NUMBER_TAG + 2;
pub const TRUE: u64 = NOT_A_NUMBER_TAG + 3;

/// Messages for `lox_type_error`, which is passed an index into this list.
pub const TYPE_ERRORS: [&str; 3] = [
    "Operand must be a number.",
    "Operands must be numbers.",
    "Operands must be two numbers or two strings.",
];
