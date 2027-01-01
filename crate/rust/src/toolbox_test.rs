use std::fs;
use std::path::PathBuf;

use capture::{Captured, StepEnd};

use crate::TestEnd;
use crate::test_support::{Project, broken_message, call_variable, ran_with};

const STEP_LIST: [&str; 5] = [
	"metadata",
	"build",
	"test",
	"merge coverage",
	"report coverage",
];

fn stopped_at(label: &str, end: fn() -> StepEnd) -> TestEnd {
	let project = Project::new().covered();
	let step = project.tool_step(|asked, call| {
		if asked == "test" {
			let root = call_variable(call, "CHECK_RUST_PROFILE_FOLDER").unwrap();
			let folder = PathBuf::from(root).join("one-1");
			fs::create_dir_all(&folder).unwrap();
			fs::write(folder.join("1.profraw"), "raw").unwrap();
		}
		(asked == label).then(end)
	});
	project.run(&step)
}

#[test]
fn stop_at_any_step_ends_the_run() {
	for label in STEP_LIST {
		assert_eq!(
			stopped_at(label, || StepEnd::Stopped),
			TestEnd::Stopped(crate::UnfinishedTest::default()),
			"{label}"
		);
	}
}

#[test]
fn time_out_at_any_step_keeps_the_output() {
	for label in STEP_LIST {
		assert_eq!(
			stopped_at(label, || {
				StepEnd::TimedOut(Captured {
					code: None,
					stderr: b"err".to_vec(),
					stdout: b"out".to_vec(),
				})
			}),
			TestEnd::TimedOut(crate::UnfinishedTest {
				finding_list: Vec::new(),
				text: "out\nerr".to_owned()
			}),
			"{label}"
		);
	}
}

#[test]
fn program_that_does_not_start_is_named() {
	for (label, program, help) in [
		("metadata", "cargo", ""),
		("build", "cargo", ""),
		("test", "cargo", ""),
		("merge coverage", "llvm-profdata", "llvm-tools component"),
		("report coverage", "llvm-cov", "llvm-tools component"),
	] {
		let message = broken_message(stopped_at(label, || {
			StepEnd::NotStarted("not found".to_owned())
		}));
		assert!(message.starts_with("cannot start "), "{message}");
		assert!(
			message.contains(&format!("{program}: not found")),
			"{message}"
		);
		assert!(message.contains(help), "{message}");
	}
}

#[test]
fn failed_llvm_tool_is_no_verdict() {
	for (label, expected) in [
		(
			"merge coverage",
			"llvm-profdata cannot merge the coverage of the tests",
		),
		(
			"report coverage",
			"llvm-cov cannot report the coverage: error: bad",
		),
	] {
		let end = stopped_at(label, || ran_with(1, "", "error: bad\n"));
		assert_eq!(
			end,
			TestEnd::Broken {
				message: expected.to_owned(),
				text: "error: bad".to_owned()
			}
		);
	}
	let end = stopped_at("report coverage", || ran_with(0, "{}", ""));
	assert_eq!(
		end,
		TestEnd::Broken {
			message: "cannot read the report of llvm-cov".to_owned(),
			text: String::new()
		}
	);
}

#[test]
fn every_process_gets_the_environment_of_the_request_and_nothing_else() {
	let mut project = Project::new();
	for (name, value) in [
		("CARGO_TERM_COLOR", "always"),
		("CHECK_RUST_PROFILE_FOLDER", "/outer"),
		("CHECK_RUST_TEST_BINARY", "outer"),
	] {
		project.env_list.push((name.into(), value.into()));
	}
	let step = project.tool_step(|_, call| {
		assert!(!call.inherits_env());
		None
	});
	assert!(project.report(&step).passed);
	for position in 0..3 {
		let env = |name: &str| step.env(position, name);
		assert_eq!(env("HOME").as_deref(), Some("/home/me"));
		assert_eq!(env("CARGO_TERM_COLOR").as_deref(), Some("never"));
		assert_eq!(env("INSTA_UPDATE").as_deref(), Some("no"));
		assert_eq!(
			env("INSTA_WORKSPACE_ROOT"),
			Some(project.root().to_string_lossy().into_owned())
		);
		assert_eq!(env("CHECK_RUST_PROFILE_FOLDER"), None);
		assert_eq!(env("CHECK_RUST_TEST_BINARY"), None);
	}
}

#[test]
fn stop_while_cargo_explains_a_failed_build_ends_the_run() {
	let project = Project::new();
	let step = project.tool_step(|label, call| {
		(label == "build").then(|| {
			if call.argv().contains(&"--no-run".as_ref()) {
				StepEnd::Stopped
			} else {
				ran_with(101, "", "error: x\n")
			}
		})
	});
	assert_eq!(
		project.run(&step),
		TestEnd::Stopped(crate::UnfinishedTest::default())
	);
}
