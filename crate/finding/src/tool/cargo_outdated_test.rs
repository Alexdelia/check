use crate::Parser;
use crate::test_support::{parse_stderr, parse_stdout, sample, view};

#[test]
fn dependency_of_many_packages_is_1_finding() {
	let parsed = parse_stdout(&Parser::CargoOutdated, sample::CARGO_OUTDATED);
	assert_eq!(
		view(&parsed),
		[
			"error  bitflags 1.3.2 -> 2.13.2 [-]\nused by member, old",
			"error  itoa 0.4.8 -> 1.0.19 [-]\nused by old",
			"error  tokio 1.40.0 -> 1.55.0 [-]\nused by old",
		]
	);
	assert!(
		parsed
			.text
			.starts_with("bitflags 1.3.2 -> 2.13.2\n\tused by")
	);
}

#[test]
fn compatible_version_is_told() {
	let stdout = br#"{"crate_name":"a","dependencies":[
{"name":"x","project":"1.0.0","compat":"1.2.0","latest":"2.0.0","kind":"Normal","platform":null},
{"name":"y","project":"1.0.0","compat":"1.2.0","latest":"---","kind":"Normal","platform":null},
{"name":"z->w","project":"1.0.0","compat":"---","latest":"Removed","kind":"Normal","platform":null}]}"#;
	let parsed = parse_stdout(&Parser::CargoOutdated, stdout);
	assert_eq!(
		view(&parsed),
		[
			"error  x 1.0.0 -> 2.0.0 [-]\nnewest compatible: 1.2.0\nused by a",
			"error  y 1.0.0 -> 1.2.0 [-]\nnewest compatible: 1.2.0\nused by a",
		]
	);
	assert!(parsed.text.contains("z->w 1.0.0: Removed"));
}

#[test]
fn clean_run_and_failure() {
	let parsed = parse_stdout(
		&Parser::CargoOutdated,
		br#"{"crate_name":"a","dependencies":[]}"#,
	);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "");
	let stderr = b"error: unclosed array, expected `]`\n --> Cargo.toml:6:7\n  |\n";
	assert_eq!(
		view(&parse_stderr(&Parser::CargoOutdated, stderr)),
		["error Cargo.toml:6:7 unclosed array, expected `]` [-]"]
	);
}
