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
