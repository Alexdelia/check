use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, view};

#[test]
fn typo_shows_its_correction() {
	let stdout = br#"{"type":"typo","path":"a.txt","line_num":1,"byte_offset":0,"typo":"teh","corrections":["the"]}
{"type":"typo","path":"a.txt","line_num":2,"byte_offset":7,"typo":"wich","corrections":["which","witch"]}
{"type":"typo","path":"a.txt","line_num":3,"byte_offset":2,"typo":"foo","corrections":null}
{"type":"typo","path":"-","line_num":4,"byte_offset":2,"typo":"teh","corrections":["the"]}
"#;
	let parsed = parse_stdout(&Parser::Typos, stdout);
	assert_eq!(
		view(&parsed),
		[
			"error a.txt:1:1 `teh` -> `the` [-]",
			"error a.txt:2:8 `wich` -> `which` or `witch` [-]",
			"error a.txt:3:3 `foo` is disallowed [-]",
			"error  `teh` -> `the` [-]",
		]
	);
	assert!(parsed.text.starts_with("a.txt:1:1: `teh` -> `the`\n"));
}

#[test]
fn typo_in_a_file_name_has_no_line() {
	let stdout = br#"{"type":"typo","path":"src/teh.txt","byte_offset":0,"typo":"teh","corrections":["the"]}"#;
	assert_eq!(
		view(&parse_stdout(&Parser::Typos, stdout)),
		["error src/teh.txt file name: `teh` -> `the` [-]"]
	);
}

#[test]
fn error_message_is_a_finding_and_a_skipped_file_is_text() {
	let stdout = br#"{"type":"error","path":"a.txt","msg":"cannot read"}
{"type":"binary_file","path":"a.png"}
{"type":"strange","path":"b"}
"#;
	let parsed = parse_stdout(&Parser::Typos, stdout);
	assert_eq!(view(&parsed), ["error a.txt cannot read [-]"]);
	assert_eq!(
		parsed.text,
		"a.txt: cannot read\na.png: binary file, skipped\n{\"type\":\"strange\",\"path\":\"b\"}"
	);
}

#[test]
fn missing_file_and_broken_configuration_are_text() {
	let parsed = parse_both(&Parser::Typos, b"", b"argument `nope.txt` is not found\n");
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "argument `nope.txt` is not found");
}
