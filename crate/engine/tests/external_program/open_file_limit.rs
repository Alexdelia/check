use std::fs;

use crate::project::{Project, engine_program};

const COUNT: usize = 24;

fn assert_all_pass(ulimit: &str, job_count: &str, body: &str) {
	let setting: String = (0..COUNT)
		.map(|number| {
			format!("[check.u{number}]\ncommand = [\"tool\", \"{number}\"]\ninput = \"recorded\"\n")
		})
		.collect::<Vec<_>>()
		.concat();
	let project = Project::new(&setting);
	project.tool("tool", &format!("echo run >>\"$top/tool.log\"\n{body}"));
	project.write("word.txt", "one\n");
	project.commit("files");
	let engine = engine_program().display().to_string();
	let script = format!("{ulimit}; exec \"$0\" run full --jobs {job_count}");
	let captured = project.run("bash", &["-c", &script, &engine]);
	assert!(
		captured.text().contains("OK 24|0/24"),
		"{ulimit}: {text}",
		text = captured.text()
	);
	assert_eq!(project.line_count("tool.log"), COUNT);
}

fn side_by_side(pause: &str) -> String {
	format!(
		"for turn in {{1..8}}; do (read -r word <word.txt; sleep {pause}; read -r word <word.txt) & done; wait"
	)
}

fn limits_told_by(setting: &str, tool: &str, word_list: &str) -> String {
	let mut project = Project::new(setting);
	project.set("CHECK_SHELL", "");
	project.write("a.txt", "a\n");
	project.commit("files");
	project.tool(tool, "ulimit -S -n >>\"$top/limit\"; shift 2; exec \"$@\"");
	let engine = engine_program().display().to_string();
	let script = format!("ulimit -S -n 300; exec \"$0\" {word_list}");
	drop(project.run("bash", &["-c", &script, &engine]));
	fs::read_to_string(project.path("limit")).unwrap_or_default()
}

#[test]
fn tool_of_the_environment_keeps_the_limit_of_open_files_of_the_caller() {
	let setting = "[shell]\ncommand = [\"tool\", \"exec\", \"--\"]\n\n[check.a]\ncommand = [\"true\"]\ninput = [\"*.txt\"]\n";
	assert_eq!(limits_told_by(setting, "tool", "run full"), "300\n");
}

#[test]
fn many_traced_checks_keep_the_limit_of_open_files_of_the_caller() {
	let body = format!(
		"[ \"$(ulimit -S -n)\" = 300 ] || exit 1; {rest}",
		rest = side_by_side("0.5")
	);
	assert_all_pass("ulimit -S -n 300", "24", &body);
}

#[test]
fn traced_checks_with_processes_side_by_side_pass_with_few_open_files() {
	for limit in ["64", "96", "256"] {
		assert_all_pass(&format!("ulimit -n {limit}"), "8", &side_by_side("0.05"));
	}
}
