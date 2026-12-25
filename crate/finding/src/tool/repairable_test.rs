use crate::Parser;
use crate::test_support::{parse_stdout, sample};

fn repairable_list(parser: &Parser, stdout: &[u8]) -> Vec<bool> {
	assert!(parser.tells_repair(), "{parser:?}");
	parse_stdout(parser, stdout)
		.finding_list
		.iter()
		.map(|finding| finding.is_repairable)
		.collect()
}

#[test]
fn lint_with_an_applicable_suggestion_can_be_repaired() {
	assert_eq!(
		repairable_list(&Parser::Cargo, sample::CARGO_LINT),
		[true, true, true, true]
	);
}

#[test]
fn compiler_error_cannot_be_repaired() {
	assert_eq!(
		repairable_list(&Parser::Cargo, sample::CARGO_TYPE),
		[false, false]
	);
}

#[test]
fn typo_with_1_correction_can_be_repaired() {
	let stdout = br#"{"type":"typo","path":"a.txt","line_num":1,"byte_offset":0,"typo":"teh","corrections":["the"]}
{"type":"typo","path":"a.txt","line_num":2,"byte_offset":7,"typo":"wich","corrections":["which","witch"]}
{"type":"typo","path":"a.txt","line_num":3,"byte_offset":2,"typo":"foo","corrections":null}
"#;
	assert_eq!(
		repairable_list(&Parser::Typos, stdout),
		[true, false, false]
	);
}

#[test]
fn ruff_fix_that_is_not_safe_is_left_out() {
	let stdout = br#"[
{"code":"F401","filename":"a.py","location":{"row":1,"column":1},"message":"a","fix":{"applicability":"safe","edits":[],"message":"b"}},
{"code":"F841","filename":"a.py","location":{"row":2,"column":1},"message":"a","fix":{"applicability":"unsafe","edits":[],"message":"b"}},
{"code":"E999","filename":"a.py","location":{"row":3,"column":1},"message":"a","fix":null}
]"#;
	assert_eq!(repairable_list(&Parser::Ruff, stdout), [true, false, false]);
}

#[test]
fn statix_suggestion_can_be_repaired() {
	let stdout = br#"{"file":"a.nix","report":[{"name":"a","severity":"Warn","diagnostics":[{"at":{"from":{"line":1,"column":1},"to":{"line":1,"column":2}},"message":"a","suggestion":{"at":{"from":{"line":1,"column":1},"to":{"line":1,"column":2}},"fix":"b"}},{"at":{"from":{"line":2,"column":1},"to":{"line":2,"column":2}},"message":"a","suggestion":null}]}]}"#;
	assert_eq!(repairable_list(&Parser::Statix, stdout), [true, false]);
}

#[test]
fn other_parser_does_not_tell() {
	assert!(!Parser::Raw.tells_repair());
	assert!(!Parser::Biome.tells_repair());
}
