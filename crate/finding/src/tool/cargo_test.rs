use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, sample, view};

#[test]
fn clean_run_keeps_the_status_lines() {
	let stdout = br#"{"reason":"compiler-artifact","target":{"name":"a"}}
{"reason":"build-finished","success":true}
"#;
	let stderr = b"    Checking a v0.1.0 (/repo)\n    Finished `dev` profile in 0.10s\n";
	let parsed = parse_both(&Parser::Cargo, stdout, stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(
		parsed.text,
		"    Checking a v0.1.0 (/repo)\n    Finished `dev` profile in 0.10s"
	);
}

#[test]
fn lint_of_lib_and_test_target_is_1_finding_with_its_fix() {
	let parsed = parse_stdout(&Parser::Cargo, sample::CARGO_LINT);
	assert_eq!(
		view(&parsed),
		[
			"warning src/lib.rs:1:5 unused import: `std::collections::HashMap` [unused_imports]\nremove the whole `use` item: delete 1:1-2:1",
			"warning src/lib.rs:10:9 unused variable: `unused` [unused_variables]\nif this is intentional, prefix it with an underscore: replace 10:9-10:15 with `_unused`",
			"warning src/lib.rs:9:8 this function could have a `#[must_use]` attribute [clippy::must_use_candidate]\nadd the attribute: at 9:1 insert `#[must_use]`",
			"warning src/lib.rs:14:5 unneeded `return` statement [clippy::needless_return]\nremove `return`: replace 14:5-14:17 with `value`, delete 14:17-14:18",
		]
	);
	assert_eq!(
		parsed.text.matches("unneeded `return` statement").count(),
		1
	);
	assert!(
		parsed
			.text
			.contains("\n14 -     return value;\n14 +     value\n")
	);
	assert!(!parsed.text.contains("\"reason\""));
}

#[test]
fn type_error_names_both_types() {
	let parsed = parse_stdout(&Parser::Cargo, sample::CARGO_TYPE);
	assert_eq!(
		view(&parsed),
		[
			"error src/lib.rs:2:5 mismatched types: expected `String`, found `u32` [E0308]\ntry using a conversion method: at 2:10 insert `.to_string()`\n1:25: expected `std::string::String` because of return type",
			"error src/lib.rs:8:5 borrow of moved value: `text` [E0382]\nconsider cloning the value if the performance cost is acceptable: at 7:14 insert `.clone()`\n7:10: value moved here\nvalue borrowed here after move\n6:9: move occurs because `text` has type `std::string::String`, which does not implement the `Copy` trait",
		]
	);
	assert!(
		parsed
			.text
			.contains("Some errors have detailed explanations")
	);
}

#[test]
fn macro_expansion_is_placed_at_the_outermost_call() {
	let parsed = parse_stdout(&Parser::Cargo, sample::CARGO_MACRO);
	assert_eq!(
		view(&parsed)[0],
		"error src/lib.rs:8:1 mismatched types: expected `u32`, found `&str` [E0308]\n3:27: expected `u32` because of return type\nin the macro at src/lib.rs:4:13"
	);
}

fn span(file: &str, line: u32, expansion: &str) -> String {
	format!(
		r#"{{"file_name":"{file}","line_start":{line},"line_end":{line},"column_start":3,"column_end":4,"is_primary":true,"label":null,"suggested_replacement":null,"expansion":{expansion}}}"#
	)
}

fn message(level: &str, text: &str, span: &str) -> Vec<u8> {
	format!(
		r#"{{"reason":"compiler-message","message":{{"message":"{text}","code":null,"level":"{level}","spans":[{span}],"children":[],"rendered":null}}}}"#
	)
	.into_bytes()
}

#[test]
fn span_of_a_foreign_macro_is_placed_in_the_project() {
	let outer = span("/rust/library/core/src/macros.rs", 9, "null");
	let middle = span("src/a.rs", 5, &format!(r#"{{"span":{outer}}}"#));
	let inner = span("<std macros>", 7, &format!(r#"{{"span":{middle}}}"#));
	let parsed = parse_stdout(&Parser::Cargo, &message("error", "bad", &inner));
	assert_eq!(view(&parsed), ["error src/a.rs:5:3 bad [-]"]);
	assert_eq!(parsed.text, "src/a.rs:5:3: bad");
	assert_eq!(
		view(&parse_stdout(
			&Parser::Cargo,
			&message("error", "bad", &outer)
		)),
		["error /rust/library/core/src/macros.rs:9:3 bad [-]"]
	);
}

#[test]
fn note_comparing_types_and_label_of_another_file_are_kept() {
	let stdout = br#"{"reason":"compiler-message","message":{"message":"bad","code":null,"level":"error","rendered":null,
"spans":[{"file_name":"a.rs","line_start":1,"line_end":1,"column_start":2,"column_end":3,"is_primary":true},
{"file_name":"b.rs","line_start":4,"line_end":4,"column_start":5,"column_end":6,"is_primary":false,"label":"declared here"}],
"children":[{"message":"expected signature `x`\nfound signature `y`","code":null,"level":"note","spans":[]},
{"message":"something else","code":null,"level":"note","spans":[]}]}}"#;
	assert_eq!(
		view(&parse_stdout(&Parser::Cargo, stdout)),
		[
			"error a.rs:1:2 bad [-]\nexpected signature `x`\nfound signature `y`\nb.rs:4:5: declared here"
		]
	);
}

#[test]
fn message_without_span_is_a_finding() {
	let parsed = parse_stdout(&Parser::Cargo, sample::CARGO_MANIFEST_KEY);
	assert_eq!(
		view(&parsed),
		[
			"warning  unknown lint: `zzz_unknown` [E0602]",
			"warning  unknown lint: `clippy::not_a_lint` [E0602]\ndid you mean: `clippy::no_effect`",
		]
	);
}

#[test]
fn lint_configuration_is_a_finding() {
	let parsed = parse_stdout(&Parser::Cargo, sample::CARGO_CONFIG_PATH);
	assert_eq!(
		view(&parsed),
		[
			"warning /repo/clippy.toml:2:12 `std::nope::a` does not refer to a reachable function [-]\nadd `allow-invalid = true` to the entry to suppress this warning"
		]
	);
}

#[test]
fn linker_error_shows_the_symbol_not_the_command() {
	let parsed = parse_stdout(&Parser::Cargo, sample::CARGO_LINK);
	let [finding] = view(&parsed).try_into().unwrap();
	assert!(
		finding.starts_with(
			"error  linking with `cc` failed: exit status: 1 [-]\nrust-lld: error: undefined symbol: not_there\n>>> referenced by main.rs:5"
		),
		"{finding}"
	);
	assert!(!finding.contains("-m64"));
	assert!(parsed.text.contains("-m64"));
}

#[test]
fn summary_and_note_are_text_only() {
	for (level, text) in [
		("error", "aborting due to 2 previous errors"),
		("warning", "1 warning emitted"),
		("warning", "12 warnings emitted"),
		(
			"failure-note",
			"For more information about this error, try `rustc --explain E1`.",
		),
		("note", "anything"),
	] {
		let parsed = parse_stdout(&Parser::Cargo, &message(level, text, ""));
		assert_eq!(view(&parsed), [""; 0], "{text}");
		assert_eq!(parsed.text, text);
	}
}

#[test]
fn compiler_crash_is_an_error() {
	let stdout = message("error: internal compiler error", "it broke", "");
	let parsed = parse_stdout(&Parser::Cargo, &stdout);
	assert_eq!(view(&parsed), ["error  it broke [-]"]);
}

#[test]
fn rendered_color_is_removed() {
	let stdout = br#"{"reason":"compiler-message","message":{"message":"bad","code":null,"level":"error","spans":[],"children":[],"rendered":"\u001b[1merror\u001b[0m: bad\n\n"}}"#;
	assert_eq!(parse_stdout(&Parser::Cargo, stdout).text, "error: bad");
}

#[test]
fn future_report_is_ignored_and_foreign_line_is_kept() {
	let stdout =
		b"{\"reason\":\"future-incompat\",\"future_incompat_report\":[]}\nhello\n{\"mine\":1}\n";
	let parsed = parse_stdout(&Parser::Cargo, stdout);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "hello\n{\"mine\":1}");
}
