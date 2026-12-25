use crate::Parser;
use crate::test_support::{parse_both, parse_stderr, parse_stdout, sample, view};

const CLEAN: &[u8] = br#"{"runs":[{"results":[],"tool":{"driver":{"name":"Hadolint"}}}]}"#;
const CONFIG_ERROR: &str = concat!(
	r#""Error parsing your config file in  '/work dir:1/.hadolint.yaml':\n"#,
	r"It should contain one of the keys 'override', 'ignored'\nor 'trustedRegistries'. ",
	r"For example:\n\nignored:\n\t- DL3000\n\t- SC1099\n\n\n",
);
const NOTHING: [&str; 0] = [];

#[test]
fn report_is_read() {
	let parsed = parse_stdout(&Parser::Hadolint, sample::HADOLINT_SARIF);
	assert_eq!(parsed.finding_list.len(), 3);
	assert_eq!(parsed.refusal, None);
	assert_eq!(
		view(&parsed)[0],
		"warning Dockerfile:1:1 Always tag the version of an image explicitly [DL3006]"
	);
}

#[test]
fn path_is_written_as_it_is() {
	let stdout = br#"{"runs":[{"results":[{"level":"error","message":{"text":"x"},"ruleId":"DL1000","locations":[{"physicalLocation":{"artifactLocation":{"uri":"a dir:1/a%20b Dockerfile"},"region":{"startLine":2}}}]}]}]}"#;
	assert_eq!(
		view(&parse_stdout(&Parser::Hadolint, stdout)),
		["error a dir:1/a%20b Dockerfile:2 x [DL1000]"]
	);
}

#[test]
fn broken_configuration_is_an_error_at_its_file_though_hadolint_passes() {
	for (reason, expected) in [
		(
			r#"expected !!seq instead of !!str\n""#,
			"expected !!seq instead of !!str",
		),
		(r#"Unexpected '\n'\n""#, r"Unexpected '\n'"),
	] {
		let stderr = format!("{CONFIG_ERROR}{reason}\n");
		let parsed = parse_both(&Parser::Hadolint, CLEAN, stderr.as_bytes());
		assert_eq!(
			view(&parsed),
			[format!("error /work dir:1/.hadolint.yaml {expected} [-]")]
		);
		assert_eq!(parsed.refusal, None);
		assert_eq!(parsed.text, stderr.trim_end());
	}
}

#[test]
fn configuration_error_over_many_lines_is_read_too() {
	let stderr = b"Error parsing your config file in  'a.yaml':\nIt should contain a key.\n\nexpected a list\n";
	assert_eq!(
		view(&parse_both(&Parser::Hadolint, CLEAN, stderr)),
		["error a.yaml expected a list [-]"]
	);
	let cut = b"Error parsing your config file";
	assert_eq!(
		view(&parse_both(&Parser::Hadolint, CLEAN, cut)),
		["error  Error parsing your config file [-]"]
	);
}

#[test]
fn crash_is_a_refusal() {
	let stderr = b"hadolint: Uncaught exception ghc-internal:IOException:\n\nabsent.Dockerfile: withBinaryFile: does not exist (No such file or directory)\n\nHasCallStack backtrace:\n  ioError, called at libraries/ghc-internal/src/GHC/Error.hs:291:5 in ghc-internal\n";
	let parsed = parse_stderr(&Parser::Hadolint, stderr);
	assert_eq!(view(&parsed), NOTHING);
	assert_eq!(
		parsed.refusal.as_deref(),
		Some("absent.Dockerfile: withBinaryFile: does not exist (No such file or directory)")
	);
	let cut = b"hadolint: Uncaught exception x\n";
	assert_eq!(
		parse_stderr(&Parser::Hadolint, cut).refusal.as_deref(),
		Some("Uncaught exception")
	);
}

#[test]
fn terminal_format_is_read_with_its_place_and_rule() {
	let stdout = b"my dir:1/Dockerfile:1 DL3006 warning: Always tag the version\nDockerfile:4 DL3059 info: Multiple `RUN`\nweb.Dockerfile:4:1 unexpected 'F' expecting '#', ADD \nother\n";
	let parsed = parse_stdout(&Parser::Hadolint, stdout);
	assert_eq!(
		view(&parsed),
		[
			"warning my dir:1/Dockerfile:1 Always tag the version [DL3006]",
			"info Dockerfile:4 Multiple `RUN` [DL3059]",
			"error web.Dockerfile:4:1 unexpected 'F' expecting '#', ADD [-]",
		]
	);
	assert!(parsed.text.ends_with("other"));
}

#[test]
fn cut_report_is_never_a_pass() {
	let whole = sample::HADOLINT_SARIF.trim_ascii_end();
	for end in (1..whole.len()).step_by(41) {
		let parsed = parse_stdout(&Parser::Hadolint, &whole[..end]);
		assert!(parsed.refusal.is_some(), "{end}");
	}
}

#[test]
fn colored_line_is_read() {
	let stdout = b"a:3 \x1b[1mDL3006\x1b[0m \x1b[1;93mwarning\x1b[0m: Always tag\n";
	assert_eq!(
		view(&parse_stdout(&Parser::Hadolint, stdout)),
		["warning a:3 Always tag [DL3006]"]
	);
}
