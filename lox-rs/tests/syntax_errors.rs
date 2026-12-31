//! Runs programs with mistakes in them, and checks every message that comes out.
//!
//! One mistake must not hide the next one: after an error, the scanner and the
//! parser go on and report the others too. The interpreter and the compiler
//! share both, so they must print the same.
//!
//! No program here gets as far as running, so this doesn't need the RISC-V tools.

use std::fs;
use std::path::Path;

mod common;
use common::{run, Outcome, COMPILER, INTERPRETER};

/// `test` names the script file, because tests run at the same time.
fn assert_errors(test: &str, source: &str, expected: &[&str]) {
    let script = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}.lox"));
    fs::write(&script, source).unwrap();

    for program in [INTERPRETER, COMPILER] {
        let Outcome { stdout, stderr, exit_code } = run(program, &script);
        let errors: Vec<&str> = stderr.lines().collect();
        assert_eq!(errors, expected, "{program}\n{source}");
        assert_eq!(stdout, "", "{program}\n{source}");
        assert_eq!(exit_code, Some(65), "{program}\n{source}");
    }
}

#[test]
fn scanner_reports_every_error() {
    assert_errors(
        "scanner_reports_every_error",
        "print 1;\n@\nprint 2; #\n\"never closed",
        &[
            "[line 2] Error: Unexpected character: @",
            "[line 3] Error: Unexpected character: #",
            "[line 4] Error: Unterminated string.",
        ],
    );
}

#[test]
fn parser_reports_every_error() {
    assert_errors(
        "parser_reports_every_error",
        "var = 1;\nprint 1;\nvar = 2;\nprint;",
        &[
            "[line 1] Expect variable name.",
            "[line 3] Expect variable name.",
            "[line 4] Error at ';': Expect expression.",
        ],
    );
}

#[test]
fn parser_skips_the_rest_of_a_bad_statement() {
    // Everything up to the `;` belongs to the first mistake.
    assert_errors(
        "parser_skips_the_rest_of_a_bad_statement",
        "1 1 ) 1 = ( 1;",
        &["[line 1] Expect ';' after expression."],
    );
}

#[test]
fn parser_starts_again_after_a_semicolon() {
    assert_errors(
        "parser_starts_again_after_a_semicolon",
        "1 1;\n2 2;",
        &[
            "[line 1] Expect ';' after expression.",
            "[line 2] Expect ';' after expression.",
        ],
    );
}

#[test]
fn parser_starts_again_at_a_statement_keyword() {
    // Line 1 has no `;`, so only the keyword can end the skipping. If it
    // doesn't, the mistake on line 2 is skipped too.
    for (keyword, message) in [
        ("class", "Error at 'class': Expect expression."), // Changes when classes are done.
        ("fun", "Expect function name."),
        ("var", "Expect variable name."),
        ("for", "Expect '(' after 'for'."),
        ("if", "Expect '(' after 'if'."),
        ("while", "Expect '(' after 'while'."),
        ("print", "Error at ')': Expect expression."),
        ("return", "Error at ')': Expect expression."),
    ] {
        assert_errors(
            "parser_starts_again_at_a_statement_keyword",
            &format!("1 1\n{keyword} );"),
            &[
                "[line 1] Expect ';' after expression.",
                &format!("[line 2] {message}"),
            ],
        );
    }
}

#[test]
fn missing_brace_is_an_error() {
    let expected = &["[line 2] Expect '}' after block."];
    assert_errors("missing_brace_after_block", "{\nprint 1;", expected);
    assert_errors("missing_brace_after_body", "fun f() {\nprint 1;", expected);
}

#[test]
fn invalid_assignment_target_is_reported_at_the_equals_sign() {
    assert_errors(
        "invalid_assignment_target_is_reported_at_the_equals_sign",
        "1\n=\n2;\nprint;",
        &[
            "[line 2] Error at '=': Invalid assignment target.",
            "[line 4] Error at ';': Expect expression.",
        ],
    );
}

#[test]
fn too_many_parameters_are_reported_at_the_first_extra_one() {
    let allowed: Vec<String> = (1..=255).map(|i| format!("p{i}")).collect();
    assert_errors(
        "too_many_parameters_are_reported_at_the_first_extra_one",
        &format!("fun f(\n{},\nextra\n) {{}}", allowed.join(", ")),
        &["[line 3] Error at 'extra': Can't have more than 255 parameters."],
    );
}

#[test]
fn too_many_arguments_are_reported_at_the_first_extra_one() {
    let allowed = vec!["nil"; 255].join(", ");
    assert_errors(
        "too_many_arguments_are_reported_at_the_first_extra_one",
        &format!("clock(\n{allowed},\nextra\n);"),
        &["[line 3] Error at 'extra': Can't have more than 255 arguments."],
    );
}
