use std::fs;

use insta::assert_snapshot;

use crate::project::Project;

const SETTING: &str = "
[check.appended]
command = [\"word\", \"-v\"]
stage = \"message\"

[check.placed]
command = [\"word\", \"{file}\", \"last\"]
pass_env = [\"PRE_COMMIT_COMMIT_MSG_FILENAME\"]
stage = \"message\"
";
const WORD: &str = "
echo \"$# $1 ${PRE_COMMIT_COMMIT_MSG_FILENAME-unset}\" >>\"$top/word.log\"
case $1 in
-v) grep --quiet . \"$2\" ;;
*) grep --quiet good \"$1\" || { echo \"bad: $(head -n 1 \"$1\")\"; exit 1; } ;;
esac
";

#[test]
fn a_command_of_the_project_judges_every_message() {
	let project = Project::new(SETTING);
	project.tool("word", WORD);
	let message = project.path("message");
	let path = message.to_str().unwrap();

	fs::write(&message, "good\n").unwrap();
	for count in [2, 4] {
		assert_eq!(project.code(&["hook", "commit-msg", path]), 0_i32);
		assert_eq!(project.line_count("word.log"), count);
	}
	let log = fs::read_to_string(project.path("word.log")).unwrap();
	let mut line_list: Vec<&str> = log.lines().take(2).collect();
	line_list.sort_unstable();
	assert_eq!(
		line_list,
		["2 -v unset".to_owned(), format!("2 {path} {path}")]
	);

	fs::write(&message, "wrong\n").unwrap();
	assert_snapshot!(
		"message_command",
		project.shown(&["hook", "commit-msg", path])
	);
	assert_eq!(project.code(&["run"]), 0_i32);
}

#[test]
fn a_command_may_write_the_message_and_runs_once() {
	let project = Project::new(
		"
preset = [\"commit-message\"]

[check.sign]
command = [\"sign\", \"b\"]
stage = \"message\"

[check.ticket]
command = [\"sign\", \"a\"]
stage = \"message\"

[check.commit-message]
limit = 10
",
	);
	project.tool(
		"sign",
		"echo \"$1\" >>\"$top/word.log\"\nsleep 0.05\nsed --in-place \"1s/\\$/ $1/\" \"$2\"",
	);
	let message = project.path("message");
	let path = message.to_str().unwrap();
	fs::write(&message, "x\n").unwrap();
	assert_eq!(project.code(&["hook", "commit-msg", path]), 0_i32);
	assert_eq!(fs::read_to_string(&message).unwrap(), "x b a\n");
	assert_eq!(project.line_count("word.log"), 2);

	fs::write(&message, "x 345678\n").unwrap();
	let shown = project.shown(&["hook", "commit-msg", path]);
	assert!(
		shown.contains("subject of 12 characters, limit 10"),
		"{shown}"
	);
	assert!(shown.contains("exit Some(1)"), "{shown}");
}
