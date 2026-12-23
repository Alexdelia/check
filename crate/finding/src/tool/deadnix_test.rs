use crate::Parser;
use crate::test_support::{parse_stdout, view};

#[test]
fn unused_binding_has_its_place() {
	let stdout = br#"{"file":"./a.nix","results":[{"column":9,"endColumn":12,"line":1,"message":"Unused lambda pattern: lib"},{"column":3,"endColumn":9,"line":3,"message":"Unused let binding: unused"}]}
{"file":"b.nix","results":[{"column":1,"endColumn":2,"line":2,"message":"Unused let binding: x"}]}
"#;
	let parsed = parse_stdout(&Parser::Deadnix, stdout);
	assert_eq!(
		view(&parsed),
		[
			"error ./a.nix:1:9 Unused lambda pattern: lib [-]",
			"error ./a.nix:3:3 Unused let binding: unused [-]",
			"error b.nix:2:1 Unused let binding: x [-]",
		]
	);
	assert!(
		parsed
			.text
			.starts_with("./a.nix:1:9: Unused lambda pattern: lib\n")
	);
}

#[test]
fn syntax_error_and_missing_file_have_a_path() {
	let stdout = br#"{"file":"broken.nix","results":[{"message":"unexpected end of file"},{"message":"unexpected end of file"}]}
{"file":"nope.nix","results":[{"message":"No such file or directory (os error 2)"}]}
"#;
	assert_eq!(
		view(&parse_stdout(&Parser::Deadnix, stdout)),
		[
			"error broken.nix unexpected end of file [-]",
			"error nope.nix No such file or directory (os error 2) [-]",
		]
	);
}
