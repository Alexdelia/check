use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, sample, view};

#[test]
fn sarif_report_is_read() {
	let parsed = parse_stdout(&Parser::Biome, sample::BIOME_SARIF);
	assert_eq!(
		view(&parsed),
		[
			"warning /repo/bad.js:3:1 This let declares a variable that is only assigned once [lint/style/useConst]",
			"error /repo/bad.js:2:7 Using == may be unsafe if you are relying on type coercion [lint/suspicious/noDoubleEquals]",
			"error /repo/bad.js:2:15 This is an unexpected use of the debugger statement [lint/suspicious/noDebugger]",
			"error /repo/bad.js:4:1 This statement must be preceded by a blank line. Add a newline before this statement [assist/source/organizeImports]",
			"error /repo/bad.js not formatted [format]",
		]
	);
	assert_eq!(parsed.text.lines().count(), 5);
}

#[test]
fn json_report_is_read() {
	let parsed = parse_stdout(&Parser::Biome, sample::BIOME_JSON);
	assert_eq!(
		view(&parsed),
		[
			"warning bad.js:3:1 This let declares a variable that is only assigned once [lint/style/useConst]\nSafe fix: Use const instead.",
			"error bad.js:2:7 Using == may be unsafe if you are relying on type coercion [lint/suspicious/noDoubleEquals]",
			"error bad.js:2:15 This is an unexpected use of the debugger statement [lint/suspicious/noDebugger]",
			"error bad.js:4:1 This statement must be preceded by a blank line. Add a newline before this statement [assist/source/organizeImports]",
			"error bad.js not formatted [format]",
		]
	);
}

#[test]
fn sarif_path_is_not_a_uri() {
	let stdout = br#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Biome","rules":[]}},"results":[{"ruleId":"parse","level":"error","message":{"text":"bad"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"/repo/a%20c.js"}}}]}]}]}"#;
	assert_eq!(
		view(&parse_stdout(&Parser::Biome, stdout)),
		["error /repo/a%20c.js bad [parse]"]
	);
}

#[test]
fn clean_run_is_empty() {
	let clean = br#"{"runs":[{"tool":{"driver":{"name":"Biome","rules":[]}},"results":[]}]}"#;
	let parsed = parse_stdout(&Parser::Biome, clean);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "");
}

#[test]
fn broken_configuration_is_text() {
	let stderr = b"/repo/biome.json:1:15 deserialize ---\n\n  x Found an unknown key `zz`.\n";
	let parsed = parse_both(&Parser::Biome, b"", stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert!(parsed.text.contains("Found an unknown key `zz`."));
}
