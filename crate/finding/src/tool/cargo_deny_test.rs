use crate::Parser;
use crate::test_support::{parse_stderr, sample, view};

#[test]
fn finding_names_the_crate_and_who_needs_it() {
	let parsed = parse_stderr(&Parser::CargoDeny, sample::CARGO_DENY);
	assert_eq!(
		view(&parsed),
		[
			"error  found 2 duplicate entries for crate 'bitflags' [duplicate]\nbitflags 1.3.2 <- tidy 0.1.0\nbitflags 2.13.2 <- tidy 0.1.0",
			"error  crate 'serde = 1.0.230' is explicitly banned [banned]\n`serde` banned here\nserde 1.0.230 <- tidy 0.1.0",
			"error  found 1 wildcard dependency for crate 'tidy' [wildcard]\ntidy 0.1.0 Cargo.toml:9: `*` wildcard dependency",
			"warning  license was not encountered: BSL-1.0 [license-not-encountered]\n`BSL-1.0` unmatched license allowance",
			"warning  license was not encountered: ISC [license-not-encountered]\n`ISC` unmatched license allowance",
			"error  addr2line 0.27.1: failed to satisfy license requirements: Apache-2.0 OR MIT [rejected]\n`Apache-2.0` rejected: license is not explicitly allowed\n`MIT` rejected: license is not explicitly allowed\naddr2line 0.27.1 <- backtrace 0.3.77 <- tokio 1.40.0 <- tidy 0.1.0",
			"error  addr2line 0.27.1: detected 'registry' source not explicitly allowed [source-not-allowed]\naddr2line 0.27.1 <- backtrace 0.3.77 <- tokio 1.40.0 <- tidy 0.1.0",
		]
	);
	assert!(parsed.text.contains("OSI approved"));
	assert!(!parsed.text.contains("\"fields\""));
}

#[test]
fn advisory_is_coded_by_its_id() {
	let parsed = parse_stderr(&Parser::CargoDeny, sample::CARGO_DENY_ADVISORY);
	assert_eq!(
		view(&parsed),
		[
			"error  tokio 1.40.0: Broadcast channel calls clone in parallel, but does not require `Sync` [RUSTSEC-2025-0023]\n1 dependent has version requirements that preclude updating:\ntidy = 0.1.0\n  - tokio = '=1.40.0'\ntokio 1.40.0 <- tidy 0.1.0"
		]
	);
	assert!(
		parsed
			.text
			.contains("Advisory: https://rustsec.org/advisories/RUSTSEC-2025-0023")
	);
}

#[test]
fn solution_comes_first() {
	let stderr = br#"{"type":"diagnostic","fields":{"code":"vulnerability","graphs":[{"Krate":{"name":"a","version":"1"},"parents":[]}],"message":"bad","notes":["ID: X","Solution: Upgrade to >=2"],"severity":"error"}}"#;
	assert_eq!(
		view(&parse_stderr(&Parser::CargoDeny, stderr)),
		["error  a 1: bad [vulnerability]\nSolution: Upgrade to >=2"]
	);
}

#[test]
fn configuration_error_is_placed_in_the_configuration() {
	let parsed = parse_stderr(&Parser::CargoDeny, sample::CARGO_DENY_CONFIG);
	let finding_list = view(&parsed);
	assert_eq!(finding_list.len(), 3);
	assert_eq!(
		finding_list[0],
		"error /repo/deny.toml:2:22 expected '[\"allow\", \"warn\", \"deny\"]': zz [unexpected-value]\n`zz` unexpected value"
	);
	assert!(finding_list[1].starts_with("error /repo/deny.toml:3:1 found 1 unexpected keys"));
	assert_eq!(
		finding_list[2],
		"error /repo/deny.toml failed to deserialize config [-]"
	);
}

#[test]
fn metadata_failure_is_reported_once_with_its_place() {
	let stderr = br#"{"fields":{"level":"ERROR","message":"failed to fetch crates:     Blocking waiting for file lock\nerror: unclosed array, expected `]`\n --> Cargo.toml:6:7\n  |\n","timestamp":"x"},"type":"log"}
{"fields":{"level":"ERROR","message":"`cargo metadata` exited with an error: error: unclosed array, expected `]`\n --> Cargo.toml:6:7\n  |\n","timestamp":"x"},"type":"log"}
{"fields":{"level":"ERROR","message":"it broke","timestamp":"x"},"type":"log"}
{"fields":{"level":"WARN","message":"no config","timestamp":"x"},"type":"log"}
"#;
	let parsed = parse_stderr(&Parser::CargoDeny, stderr);
	assert_eq!(
		view(&parsed),
		["error Cargo.toml:6:7 unclosed array, expected `]` [-]"]
	);
	assert_eq!(parsed.refusal.as_deref(), Some("it broke"));
	assert!(parsed.text.ends_with("it broke\nno config"));
}

#[test]
fn clean_run_is_empty() {
	let stderr =
		br#"{"fields":{"bans":{"errors":0,"helps":0,"notes":0,"warnings":0}},"type":"summary"}"#;
	let parsed = parse_stderr(&Parser::CargoDeny, stderr);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "");
}

#[test]
fn progress_of_cargo_is_not_the_error() {
	let stderr = br#"{"fields":{"level":"ERROR","message":"failed to fetch crates:     Updating crates.io index\nerror: cannot update the lock file /repo/Cargo.lock because --locked was passed to prevent this\n"},"type":"log"}
{"fields":{"level":"ERROR","message":"`cargo metadata` exited with an error:     Updating crates.io index\nwarning: odd\nerror: cannot update the lock file /repo/Cargo.lock because --locked was passed to prevent this\n"},"type":"log"}
"#;
	assert_eq!(
		view(&parse_stderr(&Parser::CargoDeny, stderr)),
		[
			"error /repo/Cargo.lock cannot update the lock file /repo/Cargo.lock because --locked was passed to prevent this [-]"
		]
	);
}

#[test]
fn escape_in_a_log_message_is_removed() {
	let stderr =
		br#"{"fields":{"level":"WARN","message":"\u001b[31mbad\u001b[0m thing"},"type":"log"}"#;
	assert_eq!(parse_stderr(&Parser::CargoDeny, stderr).text, "bad thing");
}
