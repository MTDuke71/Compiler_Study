//! Scores the interpreter and the compiler on the example programs from the
//! loxcraft project, which state their expected output in `// out:` comments.
//!
//! The programs that pass are listed in `tests/loxcraft_results.txt`. If one of
//! them stops passing, this test fails. If more pass, the file is updated, so
//! `git diff` shows what a new feature gained.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

mod common;
use common::{run, Outcome, COMPILER, INTERPRETER};

/// For each program: does the interpreter pass, and does the compiler?
type Results = BTreeMap<String, [bool; 2]>;
const COLUMNS: [&str; 2] = ["interpreter", "compiler"];

#[test]
fn loxcraft_examples_keep_passing() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let results = run_all(&root.join("../loxcraft/examples"));
    let results_file = root.join("tests/loxcraft_results.txt");
    let before = parse(&fs::read_to_string(&results_file).unwrap_or_default());

    let mut lost = Vec::new();
    let mut gained = [0, 0];
    for (name, passes) in &results {
        let passed = before.get(name).copied().unwrap_or_default();
        for i in 0..2 {
            match (passed[i], passes[i]) {
                (true, false) => lost.push(format!("{}: {name}", COLUMNS[i])),
                (false, true) => gained[i] += 1,
                _ => {}
            }
        }
    }
    for i in 0..2 {
        report(&format!(
            "loxcraft {}: {} of {} pass ({} new)",
            COLUMNS[i],
            count(&results, i),
            results.len(),
            gained[i]
        ));
    }

    assert!(lost.is_empty(), "These used to pass:\n{}", lost.join("\n"));
    if results != before {
        fs::write(results_file, format(&results)).unwrap();
    }
}

fn run_all(examples: &Path) -> Results {
    let mut scripts = Vec::new();
    find_scripts(examples, &mut scripts);

    let next = AtomicUsize::new(0);
    let results = Mutex::new(Results::new());
    let workers = thread::available_parallelism().map_or(4, |n| n.get().min(8));
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(script) = scripts.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = script.strip_prefix(examples).unwrap().to_str().unwrap();
                    let name = name.replace('\\', "/");
                    let passes = check(script, &name);
                    results.lock().unwrap().insert(name, passes);
                }
            });
        }
    });
    results.into_inner().unwrap()
}

fn find_scripts(dir: &Path, scripts: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            find_scripts(&path, scripts);
        } else if path.extension().is_some_and(|extension| extension == "lox") {
            scripts.push(path);
        }
    }
}

fn check(script: &Path, name: &str) -> [bool; 2] {
    let source = fs::read_to_string(script).unwrap();

    // The compiler names its files after the script, and several folders have
    // scripts with the same name. So it gets a copy with a unique one.
    let unique = format!("loxcraft_{}", name.replace('/', "_").trim_end_matches(".lox"));
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{unique}.lox"));
    fs::write(&copy, &source).unwrap();
    let compiled = run(COMPILER, &copy);
    // 101 is a Rust panic. Without this, it would look like a missing feature.
    assert_ne!(compiled.exit_code, Some(101), "{name} crashes: {}", compiled.stderr);

    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("output/compiled");
    for extension in ["ir", "s", "elf"] {
        // Missing if the program was rejected, which is fine.
        let _ = fs::remove_file(out_dir.join(format!("{unique}.{extension}")));
    }

    [run(INTERPRETER, script), compiled].map(|outcome| is_correct(&source, &outcome))
}

/// The expected error, if there is one, is written like `NameError: ...`.
/// Everything else after `// out: ` is normal output.
fn is_correct(source: &str, outcome: &Outcome) -> bool {
    let (errors, output): (Vec<&str>, Vec<&str>) = source
        .lines()
        .filter_map(|line| Some(line.split_once("// out:")?.1.trim()))
        .partition(|text| {
            text.split_once(": ").is_some_and(|(kind, _)| {
                kind.ends_with("Error") && kind.chars().all(char::is_alphanumeric)
            })
        });

    let right_ending = match errors.first() {
        Some(error) => fails_as_expected(error, outcome),
        None => outcome.exit_code == Some(0),
    };
    right_ending && outcome.stdout.lines().eq(output)
}

/// loxcraft words its errors differently, so this compares the kind of failure:
/// rejected before running (65) or stopped while running (70).
fn fails_as_expected(error: &str, outcome: &Outcome) -> bool {
    // Rejected because we lack a feature, not because the program is wrong.
    let lacks_classes =
        outcome.stderr.contains("Error at 'class'") && error != "SyntaxError: unexpected \"class\"";
    if lacks_classes || outcome.stderr.contains("The compiler doesn't support") {
        return false;
    }

    let too_many = error.contains("arguments in a function") || error.contains("parameters in a");
    if too_many {
        return outcome.exit_code == Some(65) && outcome.stderr.contains("more than 255");
    }
    let found_before_running = error.starts_with("SyntaxError")
        || error.contains("already defined")
        || error.contains("in its own initializer")
        || error.contains("inherits from itself");
    outcome.exit_code == Some(if found_before_running { 65 } else { 70 })
}

// ── The results file ──────────────────────────────────────────

fn count(results: &Results, column: usize) -> usize {
    results.values().filter(|passes| passes[column]).count()
}

fn format(results: &Results) -> String {
    let mut text = String::from("# Written by tests/loxcraft.rs. Which loxcraft examples pass?\n");
    text += &format!(
        "# interpreter {}, compiler {}, of {}\n",
        count(results, 0),
        count(results, 1),
        results.len()
    );
    for (name, passes) in results {
        let [interpreter, compiler] = passes.map(|pass| if pass { "pass" } else { "-" });
        text += &format!("{interpreter:<5} {compiler:<5} {name}\n");
    }
    text
}

fn parse(text: &str) -> Results {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            (words[2].to_string(), [words[0] == "pass", words[1] == "pass"])
        })
        .collect()
}

/// Unlike `eprintln!`, this shows up even when the test passes.
fn report(line: &str) {
    writeln!(io::stderr(), "{line}").unwrap();
}
