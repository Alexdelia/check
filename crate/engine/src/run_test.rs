use std::time::Duration;

use app::Exit;
use proc::test_support::scripted_child::ScriptedChild;
use proc::test_support::scripted_runner::ScriptedRunner;
use ui::test_support::captured::captured;
use ui::{ChildExit, ReportShown, ReportStream, Stream};

use crate::test_support::fake_project::{FakeProject, request};
use crate::{Output, RunOption, RunRequest, TARGET_RUNNER, report_setting};

const SETTING: &str =
	"[check.a]\ncommand = [\"tool\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n";

fn tool(exit: i32) -> ScriptedRunner {
	let child = ScriptedChild::default()
		.chunk(Duration::from_secs(1), Stream::Stdout, &["a.txt is odd"])
		.exit(Duration::from_secs(2), Some(ChildExit::Code(exit)));
	ScriptedRunner::default().child(&["tool"], child)
}

fn project() -> FakeProject {
	let project = FakeProject::new();
	project.write("check.toml", SETTING);
	project.write("a.txt", "a");
	project.tool("tool");
	project
}

#[test]
fn passed_run_is_1_line_and_the_next_one_starts_nothing() {
	let project = project();

	let first = project.run(&tool(0), &request());
	let second = project.run(&ScriptedRunner::default(), &request());

	assert_eq!(first.exit, Exit::Ok, "{first:?}");
	assert!(first.out.contains("OK 1|0/1 "), "{first:?}");
	assert_eq!(second.exit, Exit::Ok, "{second:?}");
	assert!(second.out.starts_with("OK 0|0/0 CACHE 1 "), "{second:?}");
}

#[test]
fn heartbeat_config_follows_the_reader() {
	let project = project();
	let mut console = captured(Some((8, 60)));
	let context = project.sandbox.context(&mut console.stdio);

	assert_eq!(report_setting(&context, false).shown, ReportShown::Executed);
	assert_eq!(report_setting(&context, true).shown, ReportShown::Every);
	assert_eq!(report_setting(&context, true).stream, ReportStream::Stdout);
}

#[test]
fn json_run_writes_1_document_and_nothing_else() {
	let project = project();
	let request = RunRequest {
		run: RunOption {
			output: Output::Json,
			..request().run
		},
		..request()
	};

	let shown = project.run(&tool(1), &request);

	assert_eq!(shown.exit, Exit::Code(1), "{shown:?}");
	assert_eq!(shown.err, "");
	assert_eq!(shown.out.lines().count(), 1);
	assert!(shown.out.contains("\"status\":\"failed\""), "{shown:?}");
}

#[test]
fn missing_setting_ends_with_78() {
	let shown = FakeProject::new().run(&ScriptedRunner::default(), &request());

	assert_eq!(shown.exit, Exit::Config);
	assert!(shown.err.starts_with("error: "), "{shown:?}");
}

#[test]
fn runner_name_is_the_one_cli_answers_to() {
	assert_eq!(TARGET_RUNNER, "target-runner");
}
