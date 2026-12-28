use std::path::Path;
use std::process::Command;

pub const INTERPRETER: &str = env!("CARGO_BIN_EXE_lox-rs");
pub const COMPILER: &str = env!("CARGO_BIN_EXE_loxc");

#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
}

pub fn run(program: &str, script: &Path) -> Outcome {
    let output = Command::new(program).arg(script).output().unwrap();
    Outcome {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        exit_code: output.status.code(),
    }
}
