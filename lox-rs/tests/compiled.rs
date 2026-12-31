//! Runs every program in `tests/compiled/` twice, once through the interpreter
//! and once compiled to RISC-V, and expects no difference.
//!
//! Needs the RISC-V tools (in WSL when run from Windows).

use std::fs;
use std::path::Path;
use std::thread;

mod common;
use common::{run, COMPILER, INTERPRETER};

#[test]
fn large_offsets_still_work_after_register_allocation() {
    // 255 parameters and two locals put the last local 2048 bytes above sp.
    // The caller also needs space for both spilled values and stack arguments.
    let names = (0..255).map(|i| format!("p{i}")).collect::<Vec<_>>().join(", ");
    let args = (0..255).map(|i| i.to_string()).collect::<Vec<_>>().join(", ");
    let source = format!(
        "fun big({names}) {{
            var first = p0 + p7;
            var last = p8 + p254;
            return first + last;
        }}
        print big({args});"
    );
    let script = Path::new(env!("CARGO_TARGET_TMPDIR")).join("large_offsets.lox");
    fs::write(&script, source).unwrap();
    let expected = run(INTERPRETER, &script);
    assert_eq!(expected.stdout.trim(), "269");
    assert_eq!(run(COMPILER, &script), expected);
}

#[test]
fn compiled_programs_match_the_interpreter() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compiled");
    let scripts: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert!(!scripts.is_empty());

    let failures: Vec<String> = thread::scope(|scope| {
        let runs: Vec<_> = scripts
            .iter()
            .map(|script| {
                scope.spawn(move || {
                    let expected = run(INTERPRETER, script);
                    let actual = run(COMPILER, script);
                    let name = script.file_name().unwrap().to_string_lossy();

                    // If the interpreter rejects the program, nothing was compared.
                    if !matches!(expected.exit_code, Some(0 | 70)) {
                        Some(format!("{name} is not a valid test: {expected:#?}"))
                    } else if actual != expected {
                        Some(format!(
                            "{name}\ninterpreter: {expected:#?}\ncompiled: {actual:#?}"
                        ))
                    } else {
                        None
                    }
                })
            })
            .collect();
        runs.into_iter()
            .filter_map(|run| run.join().unwrap())
            .collect()
    });

    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}
