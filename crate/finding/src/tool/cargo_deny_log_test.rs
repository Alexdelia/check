use serde_json::json;

use crate::test_support::{parse_stderr, view};
use crate::{Parsed, Parser};

const NOTHING: [&str; 0] = [];

fn logged(level: &str, message: &str) -> Parsed {
	let record = json!({"fields": {"level": level, "message": message}, "type": "log"});
	parse_stderr(&Parser::CargoDeny, record.to_string().as_bytes())
}

#[test]
fn log_that_names_no_file_of_the_project_is_a_refusal() {
	for (message, refusal) in [
		(
			"failed to fetch advisory database https://db.invalid/db.git with cli: failed to clone\nCloning into '/db/db.git-07'...\nfatal: unable to access 'https://db.invalid/db.git/': Could not resolve host: db.invalid\n",
			"failed to fetch advisory database https://db.invalid/db.git with cli: failed to clone Cloning into '/db/db.git-07'... fatal: unable to access 'https://db.invalid/db.git/': Could not resolve host: db.invalid",
		),
		(
			"--manifest-path must point to a Cargo.toml file",
			"--manifest-path must point to a Cargo.toml file",
		),
		(
			"failed to load `/home/me/.cargo/advisory-dbs/db-3157b0e258782691/crates/a/RUSTSEC-1.toml`",
			"failed to load `/home/me/.cargo/advisory-dbs/db-3157b0e258782691/crates/a/RUSTSEC-1.toml`",
		),
	] {
		for level in ["ERROR", "error"] {
			let parsed = logged(level, message);
			assert_eq!(view(&parsed), NOTHING);
			assert_eq!(parsed.refusal.as_deref(), Some(refusal));
			assert_eq!(parsed.text, message.trim_end());
		}
		assert_eq!(logged("WARN", message).refusal, None);
	}
}

#[test]
fn network_failure_that_names_a_manifest_is_a_refusal() {
	let parsed = logged(
		"ERROR",
		"failed to fetch crates:     Updating git repository `http://a/x.git`\nwarning: spurious network error (1 try remaining): failed to connect\nerror: failed to get `left` as a dependency of package `one v0.1.0 (/repo)`\n\nCaused by:\n  unable to update http://a/x.git\n\nCaused by:\n  failed to connect to a: Connection refused; class=Os (2)\n",
	);
	assert_eq!(view(&parsed), NOTHING);
	assert!(parsed.refusal.unwrap().starts_with("failed to get `left`"));
}

#[test]
fn broken_crate_of_the_registry_is_a_refusal() {
	let manifest = "registry/src/index.crates.io-1949cf8c6b5b557f/a-1.0.0/Cargo.toml";
	let message = |folder: &str| {
		format!("failed to fetch: error: failed to parse manifest at `{folder}/{manifest}`")
	};
	let parsed = logged("ERROR", &message("/home/me/.cargo"));
	assert_eq!(view(&parsed), NOTHING);
	assert!(parsed.refusal.is_some());
	let own = "error: failed to parse manifest at `/repo/registry/src/one/Cargo.toml`";
	assert_eq!(logged("ERROR", own).finding_list.len(), 1);
}

#[test]
fn broken_configuration_is_a_finding_however_it_is_named() {
	for (message, expected) in [
		(
			"failed to parse config from 'my deny.toml': expected a right bracket, found a newline",
			"error my deny.toml failed to parse config: expected a right bracket, found a newline [-]",
		),
		(
			"failed to read config from a/deny.toml: Permission denied (os error 13)",
			"error a/deny.toml failed to read config: Permission denied (os error 13) [-]",
		),
		(
			"failed to validate configuration file a/deny.toml",
			"error a/deny.toml failed to validate config [-]",
		),
	] {
		let parsed = logged("ERROR", message);
		assert_eq!(view(&parsed), [expected]);
		assert_eq!(parsed.refusal, None);
	}
}

#[test]
fn diagnostic_of_a_configuration_without_quotes_has_its_place() {
	let stderr = br#"{"fields":{"labels":[{"column":13,"line":2,"message":"","span":"http://127.0.0.1:9/db.git"}],"message":"advisory database url doesn't have a domain name","severity":"error"},"type":"diagnostic"}
{"fields":{"level":"ERROR","message":"failed to validate configuration file deny/deny.toml"},"type":"log"}
"#;
	assert_eq!(
		view(&parse_stderr(&Parser::CargoDeny, stderr))[0],
		"error deny/deny.toml:2:13 advisory database url doesn't have a domain name [-]"
	);
}
