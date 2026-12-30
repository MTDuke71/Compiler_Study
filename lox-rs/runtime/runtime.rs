//! The part of a compiled Lox program that isn't generated: starting, printing
//! and stopping. It is linked into every program.
//!
//! There is no operating system library underneath, only Linux system calls.

#![no_std]

use core::arch::{asm, global_asm};
use core::fmt::{self, Write};

#[path = "../src/nanbox.rs"]
#[allow(dead_code)] // some of it is only for the compiler
mod nanbox;
use nanbox::{FALSE, NIL, NOT_A_NUMBER_TAG, TRUE, TYPE_ERRORS};

// ── Called by the generated code ──────────────────────────────

#[no_mangle]
pub extern "C" fn lox_print(value: u64) {
    let mut line = Line::new();
    // Rust's own number formatting, the same as the interpreter uses.
    let _ = match value {
        NIL => writeln!(line, "nil"),
        FALSE => writeln!(line, "false"),
        TRUE => writeln!(line, "true"),
        _ => writeln!(line, "{}", f64::from_bits(value)),
    };
    line.write_to(STDOUT);
}

/// Returns 1 or 0.
#[no_mangle]
pub extern "C" fn lox_equal(a: u64, b: u64) -> u64 {
    let equal = if is_number(a) && is_number(b) {
        f64::from_bits(a) == f64::from_bits(b)
    } else {
        a == b
    };
    equal as u64
}

#[no_mangle]
pub extern "C" fn lox_type_error(error: usize) -> ! {
    let mut line = Line::new();
    let _ = writeln!(line, "Runtime error: {}", TYPE_ERRORS[error]);
    line.write_to(STDERR);
    exit(70)
}

/// The name isn't a Rust string, only an address and a length.
#[no_mangle]
pub unsafe extern "C" fn lox_undefined_variable(name: *const u8, len: usize) -> ! {
    write_all(STDERR, b"Runtime error: Undefined variable '");
    write_all(STDERR, core::slice::from_raw_parts(name, len));
    write_all(STDERR, b"'.\n");
    exit(70)
}

fn is_number(value: u64) -> bool {
    value & NOT_A_NUMBER_TAG != NOT_A_NUMBER_TAG
}

// ── Talking to Linux ──────────────────────────────────────────

const STDOUT: usize = 1;
const STDERR: usize = 2;
const SYS_WRITE: usize = 64;
const SYS_EXIT: usize = 93;

/// One line of output, collected so that it takes a single system call.
struct Line {
    bytes: [u8; 512], // the longest double is under 400 characters
    len: usize,
}

impl Line {
    fn new() -> Self {
        Line { bytes: [0; 512], len: 0 }
    }

    fn write_to(&self, file: usize) {
        write_all(file, &self.bytes[..self.len]);
    }
}

impl Write for Line {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn write_all(file: usize, mut rest: &[u8]) {
    while !rest.is_empty() {
        let written: isize;
        unsafe {
            asm!("ecall", in("a7") SYS_WRITE, inlateout("a0") file as isize => written,
                 in("a1") rest.as_ptr(), in("a2") rest.len());
        }
        if written <= 0 {
            exit(74);
        }
        rest = &rest[written as usize..];
    }
}

fn exit(code: usize) -> ! {
    unsafe { asm!("ecall", in("a7") SYS_EXIT, in("a0") code, options(noreturn)) }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(101)
}

// Linux starts the program at _start.
//
// The linker shortens the code that finds a global variable, by measuring from
// the address in gp. That only works if gp is set before anything else runs.
// This `la` itself must not be shortened: it would become `mv gp, gp`.
global_asm!(
    "    .globl _start",
    "_start:",
    "    .option push",
    "    .option norelax",
    "    la   gp, __global_pointer$",
    "    .option pop",
    "    call lox_main",
    "    li   a0, 0",
    "    li   a7, 93", // SYS_EXIT
    "    ecall",
);

// Rust expects these to exist. Normally the C library provides them.
global_asm!(
    "    .globl memcpy",
    "memcpy:",
    "    mv   t0, a0",
    "1:  beqz a2, 2f",
    "    lbu  t1, 0(a1)",
    "    sb   t1, 0(t0)",
    "    addi a1, a1, 1",
    "    addi t0, t0, 1",
    "    addi a2, a2, -1",
    "    j    1b",
    "2:  ret",
    "    .globl memset",
    "memset:",
    "    mv   t0, a0",
    "1:  beqz a2, 2f",
    "    sb   a1, 0(t0)",
    "    addi t0, t0, 1",
    "    addi a2, a2, -1",
    "    j    1b",
    "2:  ret",
    "    .globl memcmp",
    "    .globl bcmp",
    "memcmp:",
    "bcmp:",
    "1:  beqz a2, 2f",
    "    lbu  t0, 0(a0)",
    "    lbu  t1, 0(a1)",
    "    bne  t0, t1, 3f",
    "    addi a0, a0, 1",
    "    addi a1, a1, 1",
    "    addi a2, a2, -1",
    "    j    1b",
    "2:  li   a0, 0",
    "    ret",
    "3:  sub  a0, t0, t1",
    "    ret",
    // Only named by unwinding tables; panics stop the program instead.
    "    .globl rust_eh_personality",
    "rust_eh_personality:",
    "    ebreak",
);
