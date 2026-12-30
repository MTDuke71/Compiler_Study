//! The part of a compiled Lox program that isn't generated: starting, printing
//! and stopping. It is linked into every program.
//!
//! There is no operating system library underneath, only Linux system calls.

#![no_std]

use core::arch::{asm, global_asm};
use core::fmt::{self, Write};
use core::mem::{size_of, MaybeUninit};
use core::{ptr, slice};

#[path = "../src/nanbox.rs"]
#[allow(dead_code)] // some of it is only for the compiler
mod nanbox;
use nanbox::{
    FALSE, NIL, NOT_A_NUMBER_TAG, NUMBERS_OR_STRINGS, STRING_TAG, TRUE, TYPE_ERRORS,
};

// ── Called by the generated code ──────────────────────────────

#[no_mangle]
pub extern "C" fn lox_print(value: u64) {
    if let Some(text) = as_string(value) {
        write_all(STDOUT, text);
        write_all(STDOUT, b"\n");
        return;
    }
    let mut space = Space::uninit();
    let mut line = Line::new(&mut space);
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
    } else if let (Some(a), Some(b)) = (as_string(a), as_string(b)) {
        a == b
    } else {
        a == b
    };
    equal as u64
}

/// `+` when the operands aren't both numbers.
#[no_mangle]
pub extern "C" fn lox_concat(a: u64, b: u64) -> u64 {
    let (Some(a), Some(b)) = (as_string(a), as_string(b)) else {
        lox_type_error(NUMBERS_OR_STRINGS)
    };
    let len = a.len() + b.len();
    unsafe {
        let string = allocate(size_of::<usize>() + len);
        string.cast::<usize>().write(len);
        let bytes = string.add(size_of::<usize>());
        ptr::copy_nonoverlapping(a.as_ptr(), bytes, a.len());
        ptr::copy_nonoverlapping(b.as_ptr(), bytes.add(a.len()), b.len());
        STRING_TAG | string as u64
    }
}

#[no_mangle]
pub extern "C" fn lox_type_error(error: usize) -> ! {
    let mut space = Space::uninit();
    let mut line = Line::new(&mut space);
    let _ = writeln!(line, "Runtime error: {}", TYPE_ERRORS[error]);
    line.write_to(STDERR);
    exit(70)
}

/// The name isn't a Rust string, only an address and a length.
#[no_mangle]
pub unsafe extern "C" fn lox_undefined_variable(name: *const u8, len: usize) -> ! {
    write_all(STDERR, b"Runtime error: Undefined variable '");
    write_all(STDERR, slice::from_raw_parts(name, len));
    write_all(STDERR, b"'.\n");
    exit(70)
}

fn is_number(value: u64) -> bool {
    value & NOT_A_NUMBER_TAG != NOT_A_NUMBER_TAG
}

/// The bytes of a string, or None for any other value.
fn as_string(value: u64) -> Option<&'static [u8]> {
    if value & STRING_TAG != STRING_TAG {
        return None;
    }
    let string = (value & !STRING_TAG) as *const usize;
    // 'static is true: a string never changes and is never freed.
    unsafe { Some(slice::from_raw_parts(string.add(1).cast(), *string)) }
}

// ── Memory ────────────────────────────────────────────────────

/// How much to ask Linux for at a time.
const CHUNK: usize = 1 << 20;

/// The unused part of the last chunk.
static mut FREE_START: usize = 0;
static mut FREE_END: usize = 0;

/// Hands out memory from front to back, and never takes any back. A garbage
/// collector would have to find out which strings are still in use.
unsafe fn allocate(size: usize) -> *mut u8 {
    // Each string starts with a length, and some processors can only load 8
    // bytes from a multiple of 8. QEMU doesn't mind, so no test shows this.
    let size = size.next_multiple_of(8);
    if size > FREE_END - FREE_START {
        let chunk = size.max(CHUNK);
        FREE_START = map_memory(chunk);
        FREE_END = FREE_START + chunk;
    }
    let start = FREE_START;
    FREE_START += size;
    start as *mut u8
}

// ── Talking to Linux ──────────────────────────────────────────

const STDOUT: usize = 1;
const STDERR: usize = 2;
const SYS_WRITE: usize = 64;
const SYS_EXIT: usize = 93;
const SYS_MMAP: usize = 222;

/// One line of output, collected so that it takes a single system call.
struct Line<'a> {
    space: &'a mut Space,
    len: usize, // only this many bytes have been written
}

/// The longest double is under 400 characters. Clearing the space first would
/// take longer than printing. It isn't inside `Line`, because then the Rust
/// compiler clears it together with `len`.
type Space = MaybeUninit<[u8; 512]>;

impl<'a> Line<'a> {
    fn new(space: &'a mut Space) -> Self {
        Line { space, len: 0 }
    }

    fn write_to(&self, file: usize) {
        write_all(file, unsafe { slice::from_raw_parts(self.space.as_ptr().cast(), self.len) });
    }
}

impl Write for Line<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        if end > size_of::<Space>() {
            return Err(fmt::Error);
        }
        unsafe {
            let free = self.space.as_mut_ptr().cast::<u8>().add(self.len);
            ptr::copy_nonoverlapping(text.as_ptr(), free, text.len());
        }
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

/// Asks Linux for `size` bytes of memory, and returns the address.
fn map_memory(size: usize) -> usize {
    const READ_AND_WRITE: usize = 1 | 2;
    const PRIVATE_AND_NOT_A_FILE: usize = 0x02 | 0x20;
    let address: isize;
    unsafe {
        asm!("ecall", in("a7") SYS_MMAP, inlateout("a0") 0isize => address,
             in("a1") size, in("a2") READ_AND_WRITE, in("a3") PRIVATE_AND_NOT_A_FILE,
             in("a4") -1isize, in("a5") 0);
    }
    if address < 0 {
        write_all(STDERR, b"Runtime error: Out of memory.\n");
        exit(70);
    }
    address as usize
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
    // 8 bytes at a time, if both addresses are multiples of 8. They are for
    // the left side of a string `+`.
    "    or   t1, a0, a1",
    "    andi t1, t1, 7",
    "    bnez t1, 1f",
    "    li   t2, 8",
    "3:  bltu a2, t2, 1f",
    "    ld   t1, 0(a1)",
    "    sd   t1, 0(t0)",
    "    addi a1, a1, 8",
    "    addi t0, t0, 8",
    "    addi a2, a2, -8",
    "    j    3b",
    // The rest, one byte at a time.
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
