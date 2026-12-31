//! Compiles a Lox program to RISC-V and runs it on QEMU.
//!
//! Usage: cargo run -q --bin loxc -- [--stack] <script.lox>
//! Use --stack to reproduce the assembly from lessons 1-4.
//!
//! Leaves these files in output/compiled/, named after the script:
//!   NAME.ir   — the intermediate representation
//!   NAME.s    — RISC-V assembly
//!   NAME.elf  — the finished program

use std::fs;
use std::path::Path;
use std::process::{exit, Command};

use lox_rs::codegen;
use lox_rs::lower;
use lox_rs::parser::Parser;
use lox_rs::resolver::Resolver;
use lox_rs::scanner::Scanner;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mode, path) = match &args[1..] {
        [path] if path != "--stack" => (codegen::Mode::LinearScan, path),
        [flag, path] if flag == "--stack" => (codegen::Mode::Stack, path),
        _ => {
            eprintln!("Usage: loxc [--stack] <script.lox>");
            exit(64);
        }
    };
    let script = Path::new(path);
    let source = fs::read_to_string(script).unwrap_or_else(|e| {
        eprintln!("Could not read file '{path}': {e}");
        exit(66);
    });

    // The front end is shared with the interpreter.
    let mut scanner = Scanner::new(&source);
    let tokens = scanner.scan_tokens();
    if scanner.had_error {
        exit(65);
    }
    let mut parser = Parser::new(tokens);
    let mut statements = parser.parse();
    if parser.had_error {
        exit(65);
    }
    Resolver::resolve(&mut statements).unwrap_or_else(|errors| reject(errors));

    let ir = lower::lower(&statements).unwrap_or_else(|errors| reject(errors));
    let assembly = codegen::generate_with(&ir, mode);

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out_dir = root.join("output/compiled");
    let name = script.file_stem().unwrap().to_str().unwrap();
    fs::create_dir_all(&out_dir).unwrap();
    fs::write(out_dir.join(format!("{name}.ir")), ir.to_string()).unwrap();
    fs::write(out_dir.join(format!("{name}.s")), assembly).unwrap();

    exit(link_and_run(root, name));
}

fn reject(errors: Vec<String>) -> ! {
    for error in errors {
        eprintln!("{error}");
    }
    exit(65);
}

/// The RISC-V tools are Linux programs, so on Windows this goes through WSL.
fn link_and_run(root: &Path, name: &str) -> i32 {
    let mut command = if cfg!(windows) {
        let mut wsl = Command::new("wsl.exe");
        wsl.arg("--cd").arg(root).args(["-e", "bash"]);
        wsl
    } else {
        let mut bash = Command::new("bash");
        bash.current_dir(root);
        bash
    };
    let status = command
        .args(["runtime/run.sh", name])
        .status()
        .expect("could not start the RISC-V tools");
    status.code().unwrap_or(1)
}
