use std::fs;

use crate::plain::judged_like_plain;
use crate::sandbox::Sandbox;

const FLAKY_TEST: &str = "#[test]\nfn flaky() {\n\tassert_eq!(std::env::var(\"NEXTEST_ATTEMPT\").as_deref(), Ok(\"2\"));\n}\n";

fn sandbox_with(name: &str, content: &str) -> Sandbox {
	let sandbox = Sandbox::without_coverage();
	sandbox.write(name, content);
	sandbox
}

#[test]
fn flaky_test_passes_only_with_the_retries_of_the_project() {
	let sandbox = sandbox_with("part/tests/flaky.rs", FLAKY_TEST);
	assert_eq!(judged_like_plain(&sandbox).report().test_failed, 1);
	sandbox.write("nextest.toml", "[profile.default]\nretries = 1\n");
	assert!(judged_like_plain(&sandbox).report().passed);
	assert_eq!(judged_like_plain(&sandbox).label_list, ["build"]);
	sandbox.write(
		"nextest.toml",
		"[profile.default]\nretries = 1\nflaky-result = \"fail\"\n",
	);
	for _ in 0_i32..2_i32 {
		let refused = judged_like_plain(&sandbox);
		assert!(!refused.report().passed);
		assert!(refused.run_list().contains(&"part::flaky"));
		assert_ne!(refused.report().finding_list, []);
	}
}

#[test]
fn crash_fails_every_time_and_its_fix_passes() {
	let sandbox = sandbox_with(
		"part/tests/crash.rs",
		"#[test]\nfn crash() {\n\tstd::process::abort();\n}\n\n#[test]\nfn fine() {}\n",
	);
	for _ in 0_i32..2_i32 {
		let crashed = judged_like_plain(&sandbox);
		assert_eq!(crashed.report().test_failed, 1);
		assert!(crashed.run_list().contains(&"part::crash"));
		assert_eq!(crashed.report().finding_list.len(), 1);
	}
	sandbox.replace("part/tests/crash.rs", "\tstd::process::abort();\n", "");
	assert!(judged_like_plain(&sandbox).report().passed);
}

#[test]
fn binary_that_cannot_list_its_tests_fails() {
	let sandbox = sandbox_with(
		"part/tests/mute.rs",
		"fn main() {\n\tstd::process::exit(3);\n}\n",
	);
	let manifest = fs::read_to_string(sandbox.root().join("part/Cargo.toml")).unwrap();
	sandbox.write(
		"part/Cargo.toml",
		&format!("{manifest}\n[[test]]\nname = \"mute\"\nharness = false\n"),
	);
	for _ in 0_i32..2_i32 {
		let failed = judged_like_plain(&sandbox);
		assert!(!failed.report().passed);
		assert_ne!(failed.report().finding_list, []);
	}
}

#[test]
fn leaked_process_follows_the_config_of_the_project() {
	let sandbox = sandbox_with(
		"part/tests/leak.rs",
		"#[test]\nfn leak() {\n\tdrop(std::process::Command::new(\"sleep\").arg(\"2\").spawn().unwrap());\n}\n",
	);
	sandbox.write(
		"nextest.toml",
		"[profile.default]\nleak-timeout = { period = \"100ms\", result = \"fail\" }\n",
	);
	let leaked = judged_like_plain(&sandbox);
	assert!(!leaked.report().passed);
	assert_ne!(leaked.report().finding_list, []);
}
