use crate::Parser;
use crate::test_support::{parse_stderr, parse_stdout, view};

#[test]
fn syntax_error_on_stdin_has_line_and_no_path() {
	let stderr = b"error: expected pattern, found `=`\n --> <stdin>:2:9\n  |\n2 |     let = ;\n  |         ^ expected pattern\n\n";
	let parsed = parse_stderr(&Parser::Rustfmt, stderr);
	let finding = &parsed.finding_list[0];
	assert_eq!(parsed.finding_list.len(), 1);
	assert_eq!(finding.message, "expected pattern, found `=`");
	assert_eq!(finding.path, None);
	assert_eq!((finding.line, finding.column), (Some(2), Some(9)));
	assert!(parsed.text.contains("<stdin>:2:9"));
}

#[test]
fn error_in_a_file_has_its_place_and_the_summary_is_dropped() {
	let stderr = b"\x1b[1m\x1b[91merror\x1b[0m\x1b[1m: invalid attribute\x1b[0m\n \x1b[1m\x1b[94m--> \x1b[0m/repo/a.rs:1\n  |\n\nwarning: rustfmt has failed to format. See previous 1 errors.\nerror: aborting due to 1 previous error\n";
	assert_eq!(
		view(&parse_stderr(&Parser::Rustfmt, stderr)),
		["error /repo/a.rs:1 invalid attribute [-]"]
	);
}

#[test]
fn hunk_is_the_detail_of_an_unformatted_place() {
	let stdout = b"Diff in /repo/a.rs:1:\n-fn main() {let a=1;\n+fn main() {\n+    let a = 1;\n }\n \nDiff in /repo/b.rs at line 7:\n-x\nother\n-y\n";
	assert_eq!(
		view(&parse_stdout(&Parser::Rustfmt, stdout)),
		[
			"error /repo/a.rs:1 not formatted [-]\n-fn main() {let a=1;\n+fn main() {\n+    let a = 1;",
			"error /repo/b.rs:7 not formatted [-]\n-x",
		]
	);
}

#[test]
fn missing_file_and_module_are_findings() {
	assert_eq!(
		view(&parse_stderr(
			&Parser::Rustfmt,
			b"Error: file `nope.rs` does not exist\n"
		)),
		["error  file `nope.rs` does not exist [-]"]
	);
	assert_eq!(
		view(&parse_stderr(
			&Parser::Rustfmt,
			b"Error writing files: failed to resolve mod `nope`: /repo/nope.rs does not exist\n"
		)),
		["error  failed to resolve mod `nope`: /repo/nope.rs does not exist [-]"]
	);
}

#[test]
fn broken_configuration_and_formatted_code_are_text() {
	let stderr = b"The file `/repo/rustfmt.toml` failed to parse.\nError details: invalid type\n";
	let parsed = parse_stderr(&Parser::Rustfmt, stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert!(parsed.text.ends_with("invalid type"));
	assert_eq!(
		view(&parse_stdout(&Parser::Rustfmt, b"fn main() {}\n")),
		[""; 0]
	);
}

#[test]
fn place_is_the_first_changed_line() {
	let stdout = b"Diff in /repo/six.rs:3:\n fn c() {}\n \n\n-fn f() {let x=1;}\n+fn f() {\n fn g() {}\n-old\n+new\nDiff in /repo/six.rs:20:\n fn h() {}\n+\n";
	assert_eq!(
		view(&parse_stdout(&Parser::Rustfmt, stdout)),
		[
			"error /repo/six.rs:6 not formatted [-]\n-fn f() {let x=1;}\n+fn f() {\n-old\n+new",
			"error /repo/six.rs:21 not formatted [-]\n+",
		]
	);
}
