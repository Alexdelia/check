use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};

use capture::{Captured, LocalFuture};
use finding::{Finding, Parser, ToolOutput};

use crate::TestReport;
use crate::binary_list::BinaryList;
use crate::cargo_message::{CargoLog, is_message};
use crate::target_argument::target_argument_list;
use crate::test_end::{Halted, TestEnd, broken, output_text};
use crate::toolbox::{EnvMap, ToolCall, Toolbox};

const BUILT_PREFIX: &str = "Compiling ";
const CARGO: &str = "cargo";
const JOB_VARIABLE: &str = "CARGO_BUILD_JOBS";
const NEXTEST_HELP: &str = "add cargo-nextest to the environment of the project";
const NO_NEXTEST: &str = "no such command: `nextest`";
const PROFILE_VARIABLE_LIST: [&str; 2] = ["CARGO_PROFILE_DEV_DEBUG", "CARGO_PROFILE_TEST_DEBUG"];
const SMALL_DEBUG: &str = "line-tables-only";

#[derive(Debug)]
pub(crate) struct TestBuild {
	pub binary_list: BinaryList,
	pub built_set: BTreeSet<String>,
	pub cargo_log: CargoLog,
	pub listing: Vec<u8>,
}

pub(crate) fn build_env(slot: u32, instrumentation: EnvMap) -> EnvMap {
	PROFILE_VARIABLE_LIST
		.into_iter()
		.map(|name| (OsString::from(name), OsString::from(SMALL_DEBUG)))
		.chain([(JOB_VARIABLE.into(), slot.max(1).to_string().into())])
		.chain(instrumentation)
		.collect()
}

pub(crate) fn build<'run>(
	toolbox: &'run Toolbox<'run>,
	env: &'run EnvMap,
) -> LocalFuture<'run, Halted<TestBuild>> {
	Box::pin(async move {
		let captured = toolbox
			.run(ToolCall {
				argument_list: list_argument_list(toolbox),
				env,
				help: "",
				label: "build",
				line: None,
				program: OsStr::new(CARGO),
			})
			.await?;
		if !captured.passed() {
			return Err(build_failure(toolbox, env, "cargo nextest", &captured).await);
		}
		let cargo_log = CargoLog::read(&captured.stdout);
		let listing = listing_line(&captured.stdout);
		let binary_list = BinaryList::from_json(listing)
			.ok_or_else(|| {
				broken(
					"cannot read the binary list of cargo nextest",
					output_text(&captured),
				)
			})?
			.with_example_list(&cargo_log.artifact_list);
		Ok(TestBuild {
			binary_list,
			built_set: built_set(&captured),
			cargo_log,
			listing: listing.to_vec(),
		})
	})
}

pub(crate) fn build_failure<'run>(
	toolbox: &'run Toolbox<'run>,
	env: &'run EnvMap,
	tool: &'run str,
	failed: &'run Captured,
) -> LocalFuture<'run, Box<TestEnd>> {
	Box::pin(async move {
		let failure_text = output_text(failed);
		if failure_text.contains(NO_NEXTEST) {
			return broken(
				format!("cannot start cargo-nextest: {NEXTEST_HELP}"),
				failure_text,
			);
		}
		let asked = toolbox
			.run(ToolCall {
				argument_list: diagnostic_argument_list(toolbox),
				env,
				help: "",
				label: "build",
				line: None,
				program: OsStr::new(CARGO),
			})
			.await;
		match asked {
			Err(end) => end,
			Ok(captured) if captured.passed() => broken(
				format!(
					"the build passed but {tool} failed: {reason}",
					reason = first_line(&failure_text)
				),
				failure_text,
			),
			Ok(captured) if captured.code.is_none() => {
				broken("the build was killed".to_owned(), failure_text)
			}
			Ok(captured) => Box::new(TestEnd::Judged(build_report(toolbox, &captured))),
		}
	})
}

pub(crate) fn first_line(text: &str) -> &str {
	text.lines()
		.map(str::trim)
		.find(|line| line.starts_with("error"))
		.or_else(|| text.lines().map(str::trim).find(|line| !line.is_empty()))
		.unwrap_or("it printed nothing")
}

fn build_report(toolbox: &Toolbox<'_>, captured: &Captured) -> TestReport {
	let root = toolbox.request.root;
	let parsed = Parser::Cargo
		.parse(ToolOutput {
			stderr: &captured.stderr,
			stdout: &captured.stdout,
		})
		.located(root, root);
	let finding_list = if parsed.finding_list.is_empty() {
		vec![Finding::error("the tests do not build").detailed(first_line(&parsed.text))]
	} else {
		parsed.finding_list
	};
	TestReport {
		finding_list,
		text: format!("the tests do not build\n\n{text}\n", text = parsed.text),
		..TestReport::default()
	}
}

fn built_set(captured: &Captured) -> BTreeSet<String> {
	captured
		.error_text()
		.lines()
		.filter_map(|line| line.trim().strip_prefix(BUILT_PREFIX))
		.filter_map(|built| built.split(' ').next())
		.map(str::to_owned)
		.collect()
}

fn diagnostic_argument_list(toolbox: &Toolbox<'_>) -> Vec<OsString> {
	let selection = toolbox
		.request
		.argument_list
		.iter()
		.map(|argument| argument.replacen("--cargo-profile", "--profile", 1).into());
	["test", "--no-run", "--message-format", "json", "--locked"]
		.map(OsString::from)
		.into_iter()
		.chain(selection)
		.chain(target_argument_list(toolbox.request.target_dir))
		.collect()
}

fn listing_line(stdout: &[u8]) -> &[u8] {
	stdout
		.split(|byte| *byte == b'\n')
		.rfind(|line| line.starts_with(b"{") && !is_message(line))
		.unwrap_or_default()
}

fn list_argument_list(toolbox: &Toolbox<'_>) -> Vec<OsString> {
	let request = toolbox.request;
	[
		"nextest",
		"list",
		"--list-type",
		"binaries-only",
		"--message-format",
		"json",
		"--cargo-message-format",
		"json-render-diagnostics",
		"--locked",
		"--user-config-file",
		"none",
	]
	.map(OsString::from)
	.into_iter()
	.chain(request.argument_list.iter().map(OsString::from))
	.chain(target_argument_list(toolbox.request.target_dir))
	.chain(config_argument_list(toolbox))
	.collect()
}

pub(crate) fn config_argument_list(toolbox: &Toolbox<'_>) -> Vec<OsString> {
	let request = toolbox.request;
	let config = request
		.config
		.map(|path| ["--config-file".into(), path.into()]);
	let profile = request
		.profile
		.map(|name| ["--profile".into(), name.into()]);
	config.into_iter().chain(profile).flatten().collect()
}
