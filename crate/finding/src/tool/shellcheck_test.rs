use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, view};

#[test]
fn comment_comes_with_its_fix() {
	let stdout = br#"{"comments":[{"file":"bad.sh","line":2,"endLine":2,"column":6,"endColumn":8,"level":"info","code":2086,"message":"Double quote to prevent globbing and word splitting.","fix":{"replacements":[{"column":6,"endColumn":6,"endLine":2,"insertionPoint":"afterEnd","line":2,"precedence":7,"replacement":"\""},{"column":8,"endColumn":8,"endLine":2,"insertionPoint":"beforeStart","line":2,"precedence":7,"replacement":"\""}]}},{"file":"bad.sh","line":3,"endLine":3,"column":6,"endColumn":8,"level":"style","code":2181,"message":"Check exit code directly.","fix":null},{"file":"-","line":4,"endLine":4,"column":1,"endColumn":1,"level":"error","code":1072,"message":"Expected end of string.","fix":null}]}"#;
	let parsed = parse_stdout(&Parser::Shellcheck, stdout);
	assert_eq!(
		view(&parsed),
		[
			"info bad.sh:2:6 Double quote to prevent globbing and word splitting [SC2086]\nat 2:6 insert `\"`, at 2:8 insert `\"`",
			"info bad.sh:3:6 Check exit code directly [SC2181]",
			"error  Expected end of string [SC1072]",
		]
	);
	assert_eq!(parsed.finding_list[2].line, Some(4));
}

#[test]
fn only_a_file_that_is_not_followed_says_how_to_follow_it() {
	let comment = |code: u32| {
		let stdout = format!(
			r#"{{"comments":[{{"file":"a.sh","line":2,"endLine":2,"column":1,"endColumn":3,"level":"info","code":{code},"message":"Odd.","fix":null}}]}}"#
		);
		let parsed = parse_stdout(&Parser::Shellcheck, stdout.as_bytes());
		parsed.finding_list[0].detail.clone().unwrap_or_default()
	};
	for code in [1090, 1091] {
		assert!(comment(code).contains("external-sources=true"), "{code}");
	}
	assert_eq!(comment(2086), "");
}

#[test]
fn clean_run_and_missing_file() {
	let stderr = b"nope.sh: nope.sh: openBinaryFile: does not exist\n";
	let parsed = parse_both(&Parser::Shellcheck, br#"{"comments":[]}"#, stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(
		parsed.text,
		"nope.sh: nope.sh: openBinaryFile: does not exist"
	);
}

#[test]
fn comment_on_stdin_keeps_its_position_in_the_text() {
	let stdout = br#"{"comments":[{"file":"-","line":2,"endLine":2,"column":6,"endColumn":8,"level":"info","code":2086,"message":"Double quote.","fix":null}]}"#;
	assert_eq!(
		parse_stdout(&Parser::Shellcheck, stdout).text,
		"line 2:6: info: Double quote [SC2086]"
	);
}
