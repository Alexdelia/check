use std::fs;

use crate::hook_project::{commit, hook, project};
use crate::project::{Project, engine_program};

const EDIT_THEN_MEND: &str = "
if [[ ! -e $top/edited ]]; then
	echo mine >>\"$top/work/b.two\"
	echo >\"$top/edited\"
fi
exec mend \"$@\"
";
const MEND: &str = "
for file in \"$@\"; do
	content=$(<\"$file\")
	printf '%s\\n' \"${content//bad/good}\" >\"$file\"
done
";
const SETTING: &str = "
[check.a]
format = [\"edit-then-mend\"]
file = [\"*.one\"]
input = []

[check.b]
format = [\"mend\"]
file = [\"*.two\"]
input = []
";

fn text(project: &Project, name: &str) -> String {
	fs::read_to_string(project.root().join(name)).unwrap()
}

#[test]
fn edit_made_between_the_comparison_and_the_format_is_not_committed_and_not_lost() {
	let project = Project::new(SETTING);
	project.tool("edit-then-mend", EDIT_THEN_MEND);
	project.tool("mend", MEND);
	let program = engine_program();
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = program.display()
		),
	);
	project.write("a.one", "bad\n");
	project.write("b.two", "bad\n");
	project.git(&["add", "a.one", "b.two"]);

	let captured = commit(&project, &[]);

	let shown = project.masked(&captured);
	assert!(
		shown.contains("b.two changed during the repair: left alone"),
		"{shown}"
	);
	assert_eq!(captured.code, Some(1_i32));
	assert_eq!(project.blob(":a.one"), "good\n");
	assert_eq!(project.blob(":b.two"), "bad\n");
	assert_eq!(text(&project, "b.two"), "bad\nmine\n");
}

#[test]
fn user_file_named_like_a_draft_is_kept_and_judged() {
	let project = project();
	project.write(".check-2024-report", "only copy\n");
	project.write("a.md", "no end");
	project.git(&["add", "a.md"]);

	assert_eq!(commit(&project, &[]).code, Some(0_i32));
	assert_eq!(text(&project, ".check-2024-report"), "only copy\n");

	project.write(".check-99999999-abcdef", "no end");
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert_eq!(project.code(&["run", "full", "fix"]), 0_i32);
	assert_eq!(text(&project, ".check-99999999-abcdef"), "no end\n");
	assert_eq!(text(&project, ".check-2024-report"), "only copy\n");
}
