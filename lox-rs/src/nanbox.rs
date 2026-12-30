//! How a Lox value looks in 64 bits while a compiled program runs.
//!
//! A number is stored as an ordinary double. The other values use bit patterns
//! that no calculation produces: a quiet NaN with one extra bit set.
//!
//! A string doesn't fit in 64 bits, so its value is an address with a tag on
//! it. At that address are the string's length in bytes (8 bytes), and then the
//! bytes themselves. They never change, so any number of values can share them.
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

/// If all of these bits are set, the rest of the value is a string's address.
/// The sign bit tells strings apart from the values above, and an address never
/// reaches this far up.
pub const STRING_TAG: u64 = 1 << 63 | NOT_A_NUMBER_TAG;

/// The same for functions. The address leads to an object with one thing in it:
/// the address of the function's description, which is part of the program file:
///
/// ```text
/// 8 bytes   address of the code
/// 8 bytes   number of parameters
/// a string  what `print` shows, in the layout described above
/// ```
///
/// The object looks superfluous, but every time a `fun` runs, it has to make a
/// function that is only equal to itself.
pub const FUNCTION_TAG: u64 = 1 << 49 | NOT_A_NUMBER_TAG;

/// An address uses fewer bits than this. Above them is the tag.
pub const ADDRESS_BITS: u32 = 48;

/// Messages for `lox_type_error`, which is passed an index into this list.
pub const TYPE_ERRORS: [&str; 3] = [
    "Operand must be a number.",
    "Operands must be numbers.",
    "Operands must be two numbers or two strings.",
];
pub const ONE_NUMBER: usize = 0;
pub const TWO_NUMBERS: usize = 1;
pub const NUMBERS_OR_STRINGS: usize = 2;
