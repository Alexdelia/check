use std::fs;

use crate::project::Project;

const TIDY: &str = "
for file in \"$@\"; do
	text=$(<\"$file\")
	printf '%s\\n' \"${text//  / }\" >\"$file\"
done
";
const WORD: &str = "[check.word]\ncommand = [\"word\"]\nfile = [\"*.txt\"]\ninput = []\n";

fn project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("tidy", TIDY);
	project.tool("word", "exit 1");
	project.write("a.txt", "bad\n");
	project.write("a.tidy", "a  b\n");
	project
}

#[test]
fn only_checks_that_format_repair() {
	let setting =
		format!("{WORD}\n[check.tidy]\nformat = [\"tidy\"]\nfile = [\"*.tidy\"]\ninput = []\n");
	let project = project(&setting);

	assert_eq!(project.code(&["run", "fix", "formats"]), 0_i32);
	assert_eq!(
		fs::read_to_string(project.root().join("a.tidy")).unwrap(),
		"a b\n"
	);
}

#[test]
fn project_that_formats_nothing_says_so_and_passes() {
	let project = project(WORD);
	assert_eq!(
		project.shown(&["run", "fix", "formats"]),
		"nothing formats: no check has format\nexit Some(0)\n"
	);
}
