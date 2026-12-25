use crate::Parser;
use crate::test_support::{parse_both, parse_stderr, parse_stdout, sample, view};

#[test]
fn json_report_comes_with_its_fix() {
	let parsed = parse_stdout(&Parser::Statix, sample::STATIX_JSON);
	assert_eq!(
		view(&parsed),
		[
			"warning a.nix:2:26 This let-in expression has no entries [empty_let_in]\nreplace 2:26-2:45 with `{ b = (a); }`",
			"warning a.nix:2:39 Useless parentheses around value in binding [useless_parens]\nreplace 2:39-2:42 with `a`",
		]
	);
	assert!(parsed.text.starts_with("a.nix:2:26: warning: This let-in"));
}

#[test]
fn errfmt_line_is_read() {
	let stdout = b"a>b.nix>2:26:W:2:[empty_let_in] This let-in expression has no entries\nbroken.nix>1:1:E:0:[syntax_error] Unexpected end of file\n<stdin>>2:3:W:0:odd\nother\n";
	let parsed = parse_stdout(&Parser::Statix, stdout);
	assert_eq!(
		view(&parsed),
		[
			"warning a>b.nix:2:26 This let-in expression has no entries [empty_let_in]",
			"error broken.nix:1:1 Unexpected end of file [syntax_error]",
			"warning  odd [-]",
			"error  other [-]",
		]
	);
	assert!(parsed.text.ends_with("other"));
}

#[test]
fn unreadable_file_is_a_finding() {
	let stdout = b"`latin.nix` contains non-utf8 content\n[]\n";
	let parsed = parse_stdout(&Parser::Statix, stdout);
	assert_eq!(
		view(&parsed),
		["error latin.nix contains non-utf8 content [-]"]
	);
	assert!(
		parsed
			.text
			.starts_with("`latin.nix` contains non-utf8 content")
	);
}

#[test]
fn missing_file_is_a_finding() {
	let stderr = b"config error: path error: file not found: nope.nix\n";
	let parsed = parse_stderr(&Parser::Statix, stderr);
	assert_eq!(
		view(&parsed),
		["error nope.nix config error: path error: file not found: nope.nix [-]"]
	);
	assert_eq!(
		parsed.text,
		"config error: path error: file not found: nope.nix"
	);
}

#[test]
fn broken_configuration_is_a_finding_without_a_place() {
	let text = "config error: unable to parse config file: TOML parse error at line 1, column 7\n  |\n1 | zz = [\n  |       ^\nunclosed array, expected `]`\n\nother\n";
	for parsed in [
		parse_stderr(&Parser::Statix, text.as_bytes()),
		parse_stdout(&Parser::Statix, text.as_bytes()),
	] {
		assert_eq!(
			view(&parsed),
			[
				"error  config error: unable to parse config file: TOML parse error at line 1, column 7: unclosed array, expected `]` [-]",
				"error  other [-]",
			]
		);
		assert_eq!(parsed.finding_list[0].line, None);
		assert_eq!(parsed.text, text.trim_end());
	}
}

#[test]
fn every_text_that_is_no_report_is_1_error() {
	for (stdout, stderr, expected) in [
		(
			"",
			"\nthread 'main' panicked at bin/src/main.rs:3:1:\nindex out of bounds\n",
			"error  thread 'main' panicked at bin/src/main.rs:3:1: [-]\nindex out of bounds",
		),
		(
			"{\n  \"file\": \"a.nix\",\n",
			"",
			"error  the report of statix is not readable [-]\n  \"file\": \"a.nix\",",
		),
	] {
		let parsed = parse_both(&Parser::Statix, stdout.as_bytes(), stderr.as_bytes());
		assert_eq!(view(&parsed), [expected]);
	}
	let interleaved = [sample::STATIX_JSON, b"\nodd\n", sample::STATIX_JSON].concat();
	let parsed = parse_stdout(&Parser::Statix, &interleaved);
	assert_eq!(view(&parsed).len(), 3);
	assert_eq!(view(&parsed)[2], "error  odd [-]");
}
