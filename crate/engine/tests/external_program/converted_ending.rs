use std::fs;

use crate::project::Project;

const SETTING: &str = "preset = [\"line-ending\"]\n";

fn project() -> Project {
	let project = Project::new(SETTING);
	project.write(".gitattributes", "* text=auto\n*.bat text eol=crlf\n");
	project.write("f.txt", "a\nb\n");
	project.write("w.bat", "c\nd\n");
	project.commit("files");
	project
}

fn assert_end(project: &Project, argument_list: &[&str], end: &str, text: &str) {
	let shown = project.shown(argument_list);
	assert!(shown.contains(end), "{shown}");
	assert!(shown.contains(text), "{shown}");
}

#[test]
fn what_stands_on_the_disk_is_judged_when_git_stores_other_line_ends() {
	let project = project();
	let whole = ["run", "full", "--stage", "commit"];
	assert_end(&project, &whole, "exit Some(0)", "");

	project.write("f.txt", "a\r\nb\n");
	project.write("w.bat", "c\r\nd\n");
	assert_end(&project, &whole, "exit Some(1)", "f.txt");
	assert_end(&project, &whole, "exit Some(1)", "w.bat");
	assert_end(
		&project,
		&["run", "staged", "full", "--stage", "commit"],
		"exit Some(0)",
		"",
	);

	let fix = ["run", "full", "fix", "--stage", "commit"];
	assert_end(&project, &fix, "exit Some(0)", "");
	let content = |name: &str| fs::read_to_string(project.root().join(name)).unwrap();
	assert_eq!(content("f.txt"), "a\nb\n");
	assert_eq!(content("w.bat"), "c\r\nd\r\n");
	project.git(&["add", "."]);
	assert_end(&project, &whole, "exit Some(0)", "");
}

#[test]
fn a_setting_of_git_that_converts_line_ends_counts_as_an_attribute_does() {
	let project = project();
	project.git(&["config", "core.autocrlf", "input"]);
	project.write(".gitattributes", "");
	project.commit("no attribute");
	let whole = ["run", "full", "--stage", "commit"];
	assert_end(&project, &whole, "exit Some(0)", "");
	project.write("f.txt", "a\r\nb\n");
	assert_end(&project, &whole, "exit Some(1)", "f.txt");
}

#[test]
fn a_file_whose_line_ends_git_keeps_is_never_written() {
	let project = Project::new(SETTING);
	project.write(".gitattributes", "*.old -crlf\n");
	project.write("a.old", "a\r\nb\n");
	let shown = project.shown(&["run", "fix", "--stage", "commit"]);
	assert!(shown.contains("exit Some(1)"), "{shown}");
	assert!(shown.contains("a.old: not repaired"), "{shown}");
	assert_eq!(
		fs::read_to_string(project.root().join("a.old")).unwrap(),
		"a\r\nb\n"
	);
}
