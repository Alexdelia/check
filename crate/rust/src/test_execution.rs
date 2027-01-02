use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::PathBuf;

use capture::{Captured, LocalFuture};

use crate::binary_flow::BinaryFlow;
use crate::failure_cause::{FailureCauseMap, failure_cause_map};
use crate::selection::Choice;
use crate::target_runner::{NO_PROFILE, PROFILE_FILE_VARIABLE, PROFILE_FOLDER_VARIABLE};
use crate::test_build::{TestBuild, config_argument_list, first_line};
use crate::test_end::{Halted, broken, output_text};
use crate::test_event::{TestGroup, TestLog};
use crate::toolbox::{EnvMap, ToolCall, Toolbox};
use crate::{TestProgress, TestRequest};

const FIXED_ARGUMENT_LIST: [&str; 20] = [
	"nextest",
	"run",
	"--user-config-file",
	"none",
	"--no-tests",
	"pass",
	"--no-fail-fast",
	"--message-format",
	"libtest-json-plus",
	"--failure-output",
	"never",
	"--success-output",
	"never",
	"--status-level",
	"none",
	"--final-status-level",
	"none",
	"--show-progress",
	"none",
	"--no-input-handler",
];
const JSON_VARIABLE: &str = "NEXTEST_EXPERIMENTAL_LIBTEST_JSON";
const PROFILE_FOLDER: &str = "profile";
const REPORT_NAME: &str = "check.xml";
const START_PREFIX: &str = "Starting ";
const STORE_FOLDER: &str = "store";
const TEST_FAILED_CODE: i32 = 100;
const TEST_PASSED_CODE: i32 = 0;
const TEST_LIST_FAILED_CODE: i32 = 104;
const TEST_SETUP_FAILED_CODE: i32 = 105;
const TOOL_NAME: &str = "check";

#[derive(Debug)]
pub(crate) struct TestExecution {
	pub cause_map: FailureCauseMap,
	pub log: TestLog,
	pub nextest_text: String,
	pub passed: bool,
}

struct ProgressCounter<'run, 'choice> {
	flow: &'run BinaryFlow<'choice>,
	progress: &'run dyn Fn(TestProgress),
	total: RefCell<u64>,
}

impl ProgressCounter<'_, '_> {
	fn add_line(&self, line: &str) {
		if let Some(total) = started_total(line) {
			let _: u64 = self.total.replace(total);
			(self.progress)(TestProgress {
				total,
				..TestProgress::default()
			});
			return;
		}
		let before = self.flow.sum(TestGroup::ran);
		self.flow.add_line(line);
		let done = self.flow.sum(TestGroup::ran);
		if done != before {
			(self.progress)(TestProgress {
				done,
				failed: self.flow.sum(TestGroup::failed),
				kept: self.flow.sum(TestGroup::kept),
				total: done
					.max(*self.total.borrow())
					.max(self.flow.expected().unwrap_or_default()),
			});
		}
	}
}

impl TestExecution {
	pub(crate) fn has_passed(&self, choice: &Choice<'_>) -> bool {
		self.log
			.group(&choice.binary.group())
			.map_or_else(|| self.names_every_test(), TestGroup::passed_whole)
	}

	fn is_consistent(&self) -> bool {
		!self.passed || self.log.group_list().all(|(_, group)| group.passed_whole())
	}

	fn names_every_test(&self) -> bool {
		let named = self
			.log
			.sum(|group| group.expected().saturating_sub(group.ignored()));
		self.passed || self.nextest_text.lines().find_map(started_total) == Some(named)
	}
}

pub(crate) fn profile_folder(request: &TestRequest<'_>) -> PathBuf {
	request.scratch.join(PROFILE_FOLDER)
}

pub(crate) fn execute<'run, 'choice>(
	toolbox: &'run Toolbox<'run>,
	build: &'run TestBuild,
	metadata: &'run [u8],
	flow: &'run BinaryFlow<'choice>,
	progress: &'run dyn Fn(TestProgress),
) -> LocalFuture<'run, Halted<TestExecution>>
where
	'choice: 'run,
{
	Box::pin(async move {
		let argument_list = argument_list(toolbox, build, metadata, flow.selected_list)
			.map_err(|error| broken(format!("cannot prepare the test run: {error}"), ""))?;
		let counter = ProgressCounter {
			flow,
			progress,
			total: RefCell::default(),
		};
		let captured = toolbox
			.run(ToolCall {
				argument_list,
				env: &run_env(toolbox.request),
				help: "",
				label: "test",
				line: Some(&|line| counter.add_line(line)),
				program: OsStr::new("cargo"),
			})
			.await?;
		execution(toolbox.request, &captured)
	})
}

fn execution(request: &TestRequest<'_>, captured: &Captured) -> Halted<TestExecution> {
	let refused = |message: String| broken(message, output_text(captured));
	let nextest_text = captured.error_text();
	let passed = match captured.code {
		Some(TEST_PASSED_CODE) => true,
		Some(TEST_FAILED_CODE | TEST_LIST_FAILED_CODE | TEST_SETUP_FAILED_CODE) => false,
		Some(_) => {
			return Err(refused(format!(
				"cargo nextest failed: {reason}",
				reason = first_line(&nextest_text)
			)));
		}
		None => return Err(refused("cargo nextest was killed".to_owned())),
	};
	let execution = TestExecution {
		cause_map: failure_cause_map(&request.scratch.join(STORE_FOLDER)),
		log: TestLog::read(&captured.stdout),
		nextest_text,
		passed,
	};
	if execution.is_consistent() {
		Ok(execution)
	} else {
		Err(refused(
			"cargo nextest passed but its report does not name every test".to_owned(),
		))
	}
}

fn argument_list(
	toolbox: &Toolbox<'_>,
	build: &TestBuild,
	metadata: &[u8],
	selected_list: &[&Choice<'_>],
) -> io::Result<Vec<OsString>> {
	let request = toolbox.request;
	let written = |name: &str, content: &[u8]| {
		let path = request.scratch.join(name);
		fs::write(&path, content).map(|()| path.into_os_string())
	};
	let mut tool_config = OsString::from(format!("{TOOL_NAME}:"));
	tool_config.push(written(
		"nextest.toml",
		tool_config_text(request)?.as_bytes(),
	)?);
	let filter = selected_list
		.iter()
		.map(|choice| format!("binary_id(={id})", id = choice.binary.id))
		.collect::<Vec<_>>()
		.join(" | ");
	let named_list: [(&str, OsString); 4] = [
		("--cargo-metadata", written("metadata.json", metadata)?),
		(
			"--binaries-metadata",
			written("binary.json", &build.listing)?,
		),
		("--tool-config-file", tool_config),
		("--filterset", filter.into()),
	];
	Ok(FIXED_ARGUMENT_LIST
		.into_iter()
		.map(OsString::from)
		.chain(
			named_list
				.into_iter()
				.flat_map(|(name, value)| [name.into(), value]),
		)
		.chain(config_argument_list(toolbox))
		.chain(runner_argument_list(request, &build.binary_list.triple)?)
		.collect())
}

fn run_env(request: &TestRequest<'_>) -> EnvMap {
	let mut env = EnvMap::from([(JSON_VARIABLE.into(), "1".into())]);
	if request.coverage.is_some() {
		env.extend([
			(PROFILE_FILE_VARIABLE.into(), NO_PROFILE.into()),
			(
				PROFILE_FOLDER_VARIABLE.into(),
				profile_folder(request).into_os_string(),
			),
		]);
	}
	env
}

fn runner_argument_list(request: &TestRequest<'_>, triple: &str) -> io::Result<Vec<OsString>> {
	if request.coverage.is_none() {
		return Ok(Vec::new());
	}
	let argv = serde_json::to_string(request.runner)?;
	Ok(vec![
		"--config".into(),
		format!("target.{triple}.runner={argv}").into(),
	])
}

fn started_total(line: &str) -> Option<u64> {
	line.trim()
		.strip_prefix(START_PREFIX)?
		.split(' ')
		.next()?
		.parse()
		.ok()
}

fn tool_config_text(request: &TestRequest<'_>) -> io::Result<String> {
	let store = serde_json::to_string(&request.scratch.join(STORE_FOLDER))?;
	Ok(format!(
		"[store]\ndir = {store}\n\n[profile.default]\ntest-threads = {slot}\n\n[profile.default.junit]\npath = \"{REPORT_NAME}\"\n",
		slot = request.slot_count()
	))
}
