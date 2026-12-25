use crate::test_support::{parse_stderr, view};
use crate::tool::network_failure::is_network_failure;
use crate::{Finding, Parser};

const NOTHING: [&str; 0] = [];

const UNREACHABLE: &str = "    Updating crates.io index
error: failed to get `itoa` as a dependency of package `one v0.1.0 (/work dir:1/one)`

Caused by:
  failed to load source for dependency `itoa`

Caused by:
  unable to update registry `crates-io`

Caused by:
  download of config.json failed

Caused by:
  [7] Could not connect to server (Failed to connect to index.crates.io:443)
";

#[test]
fn network_that_is_down_is_a_refusal_and_never_a_finding() {
	for parser in [Parser::Cargo, Parser::CargoOutdated, Parser::Doctest] {
		let parsed = parse_stderr(&parser, UNREACHABLE.as_bytes());
		assert_eq!(view(&parsed), NOTHING);
		let refusal = parsed.refusal.unwrap();
		assert!(refusal.starts_with("failed to get `itoa`"), "{refusal}");
		assert!(refusal.contains("Could not connect to server"), "{refusal}");
		assert_eq!(refusal.lines().count(), 1);
		assert_eq!(parsed.text, UNREACHABLE.trim_end());
	}
}

#[test]
fn every_way_a_network_fails_is_known() {
	for message in [
		"[6] Could not resolve host: index.crates.io",
		"Couldn't connect to server",
		"failed to connect to 127.0.0.1: Connection refused; class=Os (2)",
		"failed to lookup address information",
		"[28] Timeout was reached (Operation timed out after 30000 ms)",
		"Temporary failure in name resolution",
		"Network is unreachable (os error 101)",
		"Connection reset by peer",
		"failed to get successful HTTP response from `x`, got 503",
		"The requested URL returned error: 502",
	] {
		assert!(is_network_failure(&Finding::error(message)), "{message}");
	}
}

#[test]
fn problem_of_the_project_is_no_network_failure() {
	for finding in [
		Finding::error("no matching package named `connection` found"),
		Finding::error("failed to get successful HTTP response from `x`, got 404"),
		Finding::error("connection refused").at("src/a.rs").line(3),
		Finding::warning("spurious network error (3 tries remaining): timeout"),
	] {
		assert!(!is_network_failure(&finding), "{finding:?}");
	}
}
