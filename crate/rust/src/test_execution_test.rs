use std::cell::RefCell;
use std::fs;

use finding::Finding;

use crate::test_support::{Project, broken_message, ran_with, test_end, test_log};
use crate::{TestEnd, TestProgress};

const ARGUMENT_TEXT: &str = "cargo nextest run --user-config-file none --no-tests pass --no-fail-fast --message-format libtest-json-plus --failure-output never --success-output never --status-level none --final-status-level none --show-progress none --no-input-handler --cargo-metadata SCRATCH/metadata.json --binaries-metadata SCRATCH/binary.json --tool-config-file check:SCRATCH/nextest.toml --filterset binary_id(=one) | binary_id(=two::bin/two) | binary_id(=two::run) --config-file /dx/nextest.toml --profile coverage";
const CONFIG_TEXT: &str = "[store]\ndir = \"SCRATCH/store\"\n\n[profile.default]\ntest-threads = 3\n\n[profile.default.junit]\npath = \"check.xml\"\n";

#[test]
fn selection_is_run_in_1_call_without_rebuilding() {
	let mut project = Project::new();
	project.config = Some("/dx/nextest.toml".into());
	project.profile = Some("coverage");
	let step = project.tool_step(|_, _| None);
	assert!(project.report(&step).passed);
	let scratch = project.path("scratch").to_string_lossy().into_owned();
	assert_eq!(
		step.argument_list()[2]
			.join(" ")
			.replace(&scratch, "SCRATCH"),
		ARGUMENT_TEXT
	);
	assert_eq!(
		step.env(2, "NEXTEST_EXPERIMENTAL_LIBTEST_JSON").as_deref(),
		Some("1")
	);
	assert_eq!(
		fs::read_to_string(project.path("scratch/nextest.toml"))
			.unwrap()
			.replace(&scratch, "SCRATCH"),
		CONFIG_TEXT
	);
	assert!(project.path("scratch/metadata.json").is_file());
	assert!(project.path("scratch/binary.json").is_file());
}

#[test]
fn slots_are_asked_again_before_the_run() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		if label == "build" {
			project.slot.set(6);
		}
		None
	});
	assert!(project.report(&step).passed);
	assert_eq!(step.env(1, "CARGO_BUILD_JOBS").as_deref(), Some("3"));
	let config = fs::read_to_string(project.path("scratch/nextest.toml")).unwrap();
	assert!(config.contains("test-threads = 6\n"), "{config}");
}

#[test]
fn coverage_runs_the_tests_through_the_runner() {
	let project = Project::new().covered();
	let step =
		project.tool_step(|label, _| (label == "merge coverage").then(|| ran_with(1, "", "")));
	drop(project.run(&step));
	let argument_list = &step.argument_list()[2];
	assert_eq!(
		argument_list[argument_list.len() - 2..],
		[
			"--config",
			r#"target.x86_64-unknown-linux-gnu.runner=["/bin/check tool","target-runner"]"#
		]
	);
	assert_eq!(
		step.env(2, "LLVM_PROFILE_FILE").as_deref(),
		Some("/dev/null")
	);
	assert_eq!(
		step.env(2, "CHECK_RUST_PROFILE_FOLDER"),
		Some(
			project
				.path("scratch/profile")
				.to_string_lossy()
				.into_owned()
		)
	);
}

#[test]
fn metadata_is_read_again_for_the_run_when_only_its_memo_is_known() {
	let project = Project::new();
	assert!(project.report(&project.tool_step(|_, _| None)).passed);
	project.write_binary("one-1", "new", "map");
	let step = project.tool_step(|_, _| None);
	assert!(project.report(&step).passed);
	let command_list: Vec<String> = step
		.argument_list()
		.into_iter()
		.map(|argument_list| argument_list[1..3].join(" "))
		.collect();
	assert_eq!(
		command_list,
		["nextest list", "metadata --format-version", "nextest run"]
	);
}

#[test]
fn progress_counts_the_tests_that_ran() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		(label == "test").then(|| {
			test_end(
				100,
				&[test_log(
					"one",
					"one",
					&[("ok", ""), ("ignored", ""), ("failed", "")],
				)],
			)
		})
	});
	let seen = RefCell::new(Vec::new());
	let end = project.run_watched(&step, &|progress: TestProgress| {
		seen.borrow_mut()
			.push((progress.done, progress.failed, progress.total));
	});
	assert_eq!(seen.into_inner(), [(0, 0, 2), (1, 0, 2), (2, 1, 2)]);
	let TestEnd::Judged(report) = end else {
		panic!("{end:?}");
	};
	assert_eq!(
		(report.test_passed, report.test_skipped, report.test_failed),
		(1, 1, 1)
	);
}

#[test]
fn refused_or_killed_nextest_is_no_verdict() {
	for (code, stderr, message) in [
		(
			Some(96_i32),
			"error: profile `x` not found\n",
			"cargo nextest failed: error: profile `x` not found",
		),
		(Some(2_i32), "", "cargo nextest failed: it printed nothing"),
		(None, "", "cargo nextest was killed"),
	] {
		let project = Project::new();
		let step = project.tool_step(|label, _| {
			(label == "test").then(|| {
				capture::StepEnd::Ran(capture::Captured {
					code,
					stderr: stderr.as_bytes().to_vec(),
					stdout: Vec::new(),
				})
			})
		});
		assert_eq!(
			project.run(&step),
			TestEnd::Broken {
				message: message.to_owned(),
				text: stderr.trim_end().to_owned()
			}
		);
		assert_eq!(project.memory.pass_count(), 0);
	}
}

#[test]
fn report_that_contradicts_the_exit_code_is_no_verdict() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		(label == "test").then(|| test_end(0, &[test_log("one", "one", &[("failed", "")])]))
	});
	assert_eq!(
		broken_message(project.run(&step)),
		"cargo nextest passed but its report does not name every test"
	);
	assert_eq!(project.memory.pass_count(), 0);
}

#[test]
fn failure_before_the_tests_records_nothing() {
	for code in [104_i32, 105_i32] {
		let project = Project::new();
		let step = project.tool_step(|label, _| {
			(label == "test").then(|| {
				ran_with(
					code,
					"",
					"info: x\nerror: creating test list failed\n\ncaused by:\n  no\n",
				)
			})
		});
		let report = project.report(&step);
		assert!(!report.passed);
		assert_eq!(
			report.finding_list,
			[Finding::error("cargo nextest failed before every test ran")
				.detailed("error: creating test list failed\ncaused by:\nno")]
		);
		assert_eq!(project.memory.pass_count(), 0);
	}
}

#[test]
fn binary_absent_from_a_failed_report_passed_only_when_every_test_is_named() {
	let log = test_log("one", "one", &[("failed", "")]);
	let run = |stderr: &str| {
		let project = Project::new();
		let step =
			project.tool_step(|label, _| (label == "test").then(|| ran_with(100, &log, stderr)));
		assert!(!project.report(&step).passed);
		project.memory.pass_count()
	};
	assert_eq!(run("Starting 1 test across 3 binaries\n"), 2);
	assert_eq!(run("Starting 2 tests across 3 binaries\n"), 0);
	assert_eq!(run(""), 0);
}

#[test]
fn scratch_that_cannot_be_written_is_no_verdict() {
	let project = Project::new();
	let step = project.tool_step(|label, _| {
		if label == "build" {
			fs::create_dir_all(project.path("scratch/metadata.json")).unwrap();
		}
		None
	});
	assert!(broken_message(project.run(&step)).starts_with("cannot prepare the test run: "));
}
