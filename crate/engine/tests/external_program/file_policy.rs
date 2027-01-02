use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};

use crate::project::Project;

const SETTING: &str = "preset = [
	\"byte-order-mark\",
	\"executable\",
	\"file-name\",
	\"line-ending\",
	\"link\",
]

[check.sorted]
file = [\"*.list\", \"requirements.txt\"]
";

fn assert_finding(project: &Project, word_list: &[&str], text: &str) {
	let shown = project.shown(&["run", "--stage", "commit"]);
	assert!(shown.contains("exit Some(1)"), "{shown}");
	for word in word_list {
		assert!(shown.contains(word), "{word}: {shown}");
	}
	assert!(shown.contains(text), "{shown}");
}

fn assert_passed(project: &Project, argument_list: &[&str]) {
	let shown = project.shown(argument_list);
	assert!(shown.contains("exit Some(0)"), "{shown}");
}

fn project() -> Project {
	let project = Project::new(SETTING);
	project.write("plain", "a\n");
	project.commit("setting");
	project
}

#[test]
fn a_twin_in_another_case_is_told_at_the_touched_name() {
	let project = project();
	project.write("Plain", "b\n");
	assert_finding(&project, &["KO file-name", "Plain"], "plain");
	fs::remove_file(project.root().join("Plain")).unwrap();
	assert_passed(&project, &["run", "--stage", "commit"]);
}

#[test]
fn an_executable_without_a_first_line_is_told_and_its_mode_is_asked_again() {
	let project = project();
	let path = project.root().join("tool");
	project.write("tool", "echo\n");
	assert_passed(&project, &["run", "--stage", "commit"]);
	fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();
	assert_finding(&project, &["KO executable", "tool"], "#!");
	fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
	assert_passed(&project, &["run", "--stage", "commit"]);
}

#[test]
fn a_link_is_judged_again_when_its_target_goes() {
	let project = project();
	project.write("target", "a\n");
	symlink("target", project.root().join("way")).unwrap();
	project.commit("link");
	assert_passed(&project, &["run", "full", "--stage", "commit"]);
	fs::remove_file(project.root().join("target")).unwrap();
	assert_finding(&project, &["KO link", "way"], "target");
}

#[test]
fn the_attribute_decides_the_line_end_and_fix_writes_only_line_ends() {
	let project = project();
	let path = project.root().join("mixed");
	project.write("mixed", "a\r\nb \r\nc\n\n\nend");
	assert_finding(&project, &["KO line-ending", "mixed"], "lf");
	assert_passed(&project, &["run", "fix", "--stage", "commit"]);
	assert_eq!(fs::read_to_string(&path).unwrap(), "a\nb \nc\n\n\nend");
	project.write(".gitattributes", "mixed eol=lf\n");
	project.write("mixed", "a\r\nb\r\n");
	assert_finding(&project, &["KO line-ending"], "its git attribute says lf");
	assert_passed(&project, &["run", "fix", "--stage", "commit"]);
	assert_eq!(fs::read_to_string(&path).unwrap(), "a\nb\n");
}

#[test]
fn a_byte_order_mark_and_an_unsorted_list_are_repaired_once() {
	let project = project();
	project.write("mark", "\u{feff}a\n");
	project.write("a.list", "b\na\nb");
	project.write("requirements.txt", "b==1 \\\n    --hash=x\n# about a\na\n");
	assert_finding(&project, &["KO byte-order-mark", "KO sorted"], "a.list");
	assert_passed(&project, &["run", "fix", "--stage", "commit"]);
	for (name, text) in [
		("mark", "a\n"),
		("a.list", "a\nb\nb"),
		("requirements.txt", "# about a\na\nb==1 \\\n    --hash=x\n"),
	] {
		assert_eq!(
			fs::read_to_string(project.root().join(name)).unwrap(),
			text,
			"{name}"
		);
	}
}

#[test]
fn a_link_to_a_file_git_ignores_has_its_target_while_that_is_there() {
	let project = project();
	project.write(".gitignore", "made\n");
	project.write("made", "a\n");
	symlink("made", project.root().join("way")).unwrap();
	project.commit("link");
	assert_passed(&project, &["run", "full", "--stage", "commit"]);
	fs::remove_file(project.root().join("made")).unwrap();
	let shown = project.shown(&["run", "full", "force", "--stage", "commit"]);
	assert!(shown.contains("KO link"), "{shown}");
}
