use capture::{Call, Capture as _, System};
use tempfile::TempDir;

use crate::program::program_on_path;
use crate::sandbox::{Outcome, Sandbox};

pub(crate) fn judged_like_plain(sandbox: &Sandbox) -> Outcome {
	let outcome = sandbox.run();
	let report = outcome.report();
	assert_eq!(
		report.passed,
		plain_passes(sandbox),
		"{text}",
		text = report.text
	);
	outcome
}

fn plain_passes(sandbox: &Sandbox) -> bool {
	let target = TempDir::new_in(sandbox.folder.path()).unwrap();
	let call = sandbox.env_list().into_iter().fold(
		Call::new(program_on_path("cargo"), sandbox.root())
			.argument_list([
				"nextest",
				"run",
				"--locked",
				"--workspace",
				"--no-fail-fast",
				"--config-file",
				"nextest.toml",
				"--no-tests",
				"pass",
			])
			.env_clear()
			.env("CARGO_TARGET_DIR", target.path()),
		|call, (name, value)| call.env(name, value),
	);
	System.run(&call).unwrap().passed()
}
