use std::time::Duration;

use proc::test_support::scripted_child::ScriptedChild;
use proc::test_support::scripted_runner::ScriptedRunner;
use ui::{ChildExit, Stream};

use crate::test_support::fake_project::{FakeProject, request};

const PATTERN: &str = "parser = { pattern = \"(?<path>[^:]+):(?<line>[0-9]+): (?<message>.+)\" }\n";

fn failing(line_list: &[String]) -> ScriptedChild {
	let text_list: Vec<&str> = line_list.iter().map(String::as_str).collect();
	ScriptedChild::default()
		.chunk(Duration::from_secs(1), Stream::Stdout, &text_list)
		.exit(Duration::from_secs(2), Some(ChildExit::Code(1)))
}

fn finding_list(count: usize) -> Vec<String> {
	(1..=count)
		.map(|line| format!("a.txt:{line}: odd word {line}"))
		.collect()
}

fn project(name_list: &[&str]) -> FakeProject {
	let project = FakeProject::new();
	let setting: Vec<String> = name_list
		.iter()
		.map(|name| {
			project.tool(name);
			format!("[check.{name}]\ncommand = [\"{name}\"]\ninput = [\"*.txt\"]\n{PATTERN}\n")
		})
		.collect();
	project.write("check.toml", &setting.concat());
	project.write("a.txt", "a");
	project
}

#[test]
fn check_shows_30_findings_and_counts_the_rest() {
	let runner = ScriptedRunner::default().child(&["a"], failing(&finding_list(35)));
	let shown = project(&["a"]).run(&runner, &request()).out;

	assert_eq!(shown.matches(": odd word").count(), 30, "{shown}");
	assert!(shown.contains("+5 more"), "{shown}");
	assert!(shown.contains("check report --all "), "{shown}");
}

#[test]
fn run_shows_60_findings_and_counts_the_rest() {
	let name_list = ["a", "b", "c"];
	let runner =
		name_list
			.iter()
			.enumerate()
			.fold(ScriptedRunner::default(), |known, (position, name)| {
				let line_list: Vec<String> = finding_list(25)
					.iter()
					.map(|line| format!("{line} of {position}"))
					.collect();
				known.child(&[name], failing(&line_list))
			});
	let shown = project(&name_list).run(&runner, &request()).out;

	assert_eq!(shown.matches(": odd word").count(), 60, "{shown}");
	assert!(shown.contains("findings not shown: 15"), "{shown}");
}

#[test]
fn finding_told_by_another_check_is_only_counted() {
	let runner = ScriptedRunner::default()
		.child(&["a"], failing(&finding_list(2)))
		.child(&["b"], failing(&finding_list(3)));
	let shown = project(&["a", "b"]).run(&runner, &request()).out;

	assert_eq!(shown.matches(": odd word").count(), 3, "{shown}");
	assert!(shown.contains("2 same as "), "{shown}");
}

#[test]
fn bare_exit_codes_of_two_checks_are_two_problems() {
	let failing =
		|| ScriptedChild::default().exit(Duration::from_secs(1), Some(ChildExit::Code(1)));
	let runner = ScriptedRunner::default()
		.child(&["a"], failing())
		.child(&["b"], failing());
	let shown = project(&["a", "b"]).run(&runner, &request()).out;

	assert_eq!(shown.matches("exit code 1").count(), 2, "{shown}");
	assert!(!shown.contains("same as"), "{shown}");
}
