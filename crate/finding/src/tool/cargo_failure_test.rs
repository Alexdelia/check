use crate::Parser;
use crate::test_support::{parse_both, parse_stderr, view};

const NOTHING: [&str; 0] = [];

fn finding_list(stderr: &str) -> Vec<String> {
	let parsed = parse_stderr(&Parser::Cargo, stderr.as_bytes());
	assert_eq!(parsed.text, stderr.trim_end());
	view(&parsed)
}

#[test]
fn manifest_error_has_its_place() {
	assert_eq!(
		finding_list(
			"error: unclosed array, expected `]`\n --> Cargo.toml:6:7\n  |\n6 | zz = [\n  |       ^\n"
		),
		["error Cargo.toml:6:7 unclosed array, expected `]` [-]"]
	);
	assert_eq!(
		finding_list(
			"error: failed to parse manifest at `/repo/a/Cargo.toml`\n\nCaused by:\n  no targets specified in the manifest\n"
		),
		[
			"error /repo/a/Cargo.toml failed to parse manifest at `/repo/a/Cargo.toml`: no targets specified in the manifest [-]"
		]
	);
}

#[test]
fn cause_chain_is_1_message() {
	assert_eq!(
		finding_list(
			"error: failed to load manifest for dependency `zz`\n\nCaused by:\n  failed to read `/repo/zz/Cargo.toml`\n\nCaused by:\n  No such file or directory (os error 2)\n"
		),
		[
			"error /repo/zz/Cargo.toml failed to load manifest for dependency `zz`: failed to read `/repo/zz/Cargo.toml`: No such file or directory (os error 2) [-]"
		]
	);
}

#[test]
fn toml_position_in_a_cause_is_used() {
	assert_eq!(
		finding_list(
			"error: could not load Cargo configuration\n\nCaused by:\n  could not parse TOML configuration in `/repo/.cargo/config.toml`\n\nCaused by:\n  TOML parse error at line 1, column 7\n    |\n  1 | zz = [\n    |       ^\n  unclosed array, expected `]`\n"
		),
		[
			"error /repo/.cargo/config.toml:1:7 could not load Cargo configuration: could not parse TOML configuration in `/repo/.cargo/config.toml`: TOML parse error at line 1, column 7: unclosed array, expected `]` [-]"
		]
	);
}

#[test]
fn resolution_failure_names_the_manifest_that_asks() {
	assert_eq!(
		finding_list(
			"error: no matching package named `nope` found\nlocation searched: crates.io index\nrequired by package `resolve v0.1.0 (/repo/resolve)`\nnote: offline mode (via `--offline`) can sometimes cause surprising resolution failures\nhelp: if this error is too confusing you may wish to retry without `--offline`\n"
		),
		[
			"error /repo/resolve/Cargo.toml no matching package named `nope` found [-]\nlocation searched: crates.io index\nrequired by package `resolve v0.1.0 (/repo/resolve)`"
		]
	);
}

#[test]
fn lock_file_and_virtual_manifest_have_a_path() {
	assert_eq!(
		finding_list(
			"error: cannot create the lock file /repo/Cargo.lock because --locked was passed to prevent this\n"
		),
		[
			"error /repo/Cargo.lock cannot create the lock file /repo/Cargo.lock because --locked was passed to prevent this [-]"
		]
	);
	assert_eq!(
		finding_list(
			"error: manifest path `/repo/empty` contains no package: The manifest is virtual, and the workspace has no members.\n"
		),
		[
			"error /repo/empty manifest path `/repo/empty` contains no package: The manifest is virtual, and the workspace has no members [-]"
		]
	);
}

#[test]
fn manifest_lint_has_code_and_help() {
	assert_eq!(
		finding_list(
			"    Checking dead v0.1.0 (/repo)\nerror: unused dependency `clean`\n  --> Cargo.toml:11:1\n   |\n11 | clean = { path = \"../clean\" }\n   | ^^^^^\n   |\n   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`\nhelp: consider removing the dependency on `clean`\nerror: could not finalize `dead` (manifest) due to 1 previous error\n"
		),
		[
			"error Cargo.toml:11:1 unused dependency `clean` [cargo::unused_dependencies]\nconsider removing the dependency on `clean`"
		]
	);
	assert_eq!(
		finding_list(
			"warning: Cargo.toml: unused manifest key: package.zz\nwarning: `a` (manifest) generated 1 warning\n"
		),
		["warning Cargo.toml unused manifest key: package.zz [-]"]
	);
}

#[test]
fn build_script_failure_ends_with_its_last_lines() {
	let line_list = ["1", "2", "3", "4", "5", "6", "7"].map(|line| format!("  line {line}\n"));
	let stderr = format!(
		"   Compiling script v0.1.0 (/repo/script)\nerror: failed to run custom build command for `script v0.1.0 (/repo/script)`\n\nCaused by:\n  process didn't exit successfully: `/target/debug/build_script_build` (exit status: 3)\n  --- stdout\n  cargo:warning=careful\n\n  --- stderr\n{text}",
		text = line_list.concat()
	);
	assert_eq!(
		finding_list(&stderr),
		[
			"error /repo/script/Cargo.toml failed to run custom build command for `script v0.1.0 (/repo/script)` [-]\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7"
		]
	);
}

#[test]
fn build_script_panic_is_placed_in_the_script() {
	assert_eq!(
		finding_list(
			"error: failed to run custom build command for `script v0.1.0 (/repo)`\n\nCaused by:\n  process didn't exit successfully: `/target/build_script_build` (exit status: 101)\n  --- stderr\n\n  thread 'main' (830655) panicked at build.rs:3:7:\n  libfoo not found\n  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"
		),
		[
			"error build.rs:3:7 failed to run custom build command for `script v0.1.0 (/repo)` [-]\nlibfoo not found"
		]
	);
}

#[test]
fn build_script_message_is_a_finding_and_its_summary_is_not() {
	assert_eq!(
		finding_list(
			"warning: script@0.1.0: careful here\nerror: script@0.1.0: need libfoo\nerror: build script logged errors\n"
		),
		[
			"warning  script@0.1.0: careful here [-]",
			"error  script@0.1.0: need libfoo [-]"
		]
	);
}

#[test]
fn killed_compiler_is_a_finding_without_its_command() {
	assert_eq!(
		finding_list(
			"error: could not compile `clean` (lib)\n\nCaused by:\n  process didn't exit successfully: `rustc --crate-name clean /repo/src/lib.rs --cfg 'x'` (signal: 9, SIGKILL: kill)\n"
		),
		[
			"error  could not compile `clean` (lib): process didn't exit successfully (signal: 9, SIGKILL: kill) [-]"
		]
	);
}

#[test]
fn summary_line_is_dropped() {
	assert_eq!(
		finding_list(
			"error: could not compile `a` (lib) due to 2 previous errors; 1 warning emitted\nwarning: build failed, waiting for other jobs to finish...\nwarning: `a` (lib) generated 3 warnings (run `cargo fix` to apply 1 suggestion)\nwarning: spurious network error (3 tries remaining): timeout\nwarning: the following packages contain code that will be rejected by a future version of Rust: a v1\nnote: to see what the problems were, use the option `--future-incompat-report`\n"
		),
		NOTHING
	);
}

#[test]
fn bare_failure_counts_only_when_nothing_explains_it() {
	let stderr = b"error: could not document `doc`\n";
	assert_eq!(
		view(&parse_stderr(&Parser::Cargo, stderr)),
		["error  could not document `doc` [-]"]
	);
	let stdout = br#"{"reason":"compiler-message","message":{"message":"bad","code":null,"level":"error","spans":[]}}"#;
	assert_eq!(
		view(&parse_both(&Parser::Cargo, stdout, stderr)),
		["error  bad [-]"]
	);
}

#[test]
fn exit_status_of_the_compiler_counts_only_when_nothing_explains_it() {
	let command = format!(
		"rustc --crate-name a {argument}",
		argument = "--cfg x ".repeat(600)
	);
	let status = format!("process didn't exit successfully: `{command}` (exit status: 1)");
	let stdout = br#"{"reason":"compiler-message","message":{"message":"mismatched types","code":null,"level":"error","spans":[]}}"#;
	let text_list = [
		format!("error: {status}\n"),
		format!("error: could not compile `a` (lib)\n\nCaused by:\n  {status}\n"),
	];
	for text in &text_list {
		assert_eq!(
			view(&parse_both(&Parser::Cargo, stdout, text.as_bytes())),
			["error  mismatched types [-]"]
		);
		assert_eq!(finding_list(text).len(), 1, "{text}");
	}
	let killed = text_list[1].replace("exit status: 1", "signal: 9, SIGKILL: kill");
	assert_eq!(
		view(&parse_both(&Parser::Cargo, stdout, killed.as_bytes())).len(),
		2
	);
}

#[test]
fn cause_that_looks_like_a_status_is_kept() {
	assert_eq!(
		finding_list(
			"error: failed to open: /repo/Cargo.lock\n\nCaused by:\n  Permission denied (os error 13)\n"
		),
		[
			"error /repo/Cargo.lock failed to open: /repo/Cargo.lock: Permission denied (os error 13) [-]"
		]
	);
	assert_eq!(
		finding_list(
			"error: failed to run custom build command for `script v0.1.0 (/repo)`\n\nCaused by:\n  process didn't exit successfully: `/target/build_script_build` (exit status: 1)\n  --- stderr\n  cannot generate schema.json:\n  Permission denied (os error 13)\n  run make schema first\nwarning: build failed, waiting for other jobs to finish...\n"
		),
		[
			"error /repo/Cargo.toml failed to run custom build command for `script v0.1.0 (/repo)` [-]\ncannot generate schema.json:\nPermission denied (os error 13)\nrun make schema first"
		]
	);
}

#[test]
fn cause_without_text_leaves_no_colon() {
	assert_eq!(
		finding_list("error: it broke\n\nCaused by:\n    Finished x\n"),
		["error  it broke [-]"]
	);
}
