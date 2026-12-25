use std::fs;

use insta::assert_snapshot;

use crate::project::Project;

const SETTING: &str = "
preset = [\"final-newline\"]

[check.tidy]
format = [\"tidy\"]
file = [\"*.tidy\"]
input = []

[check.word]
command = [\"word\"]
file = [\"*.txt\"]
fix = [\"mend\"]
input = []
";
const TIDY: &str = "
for file in \"$@\"; do
	text=$(<\"$file\")
	printf '%s\\n' \"${text//  / }\" >\"$file\"
done
";
const WORD: &str = "
echo \"$*\" >>\"$top/word.log\"
grep -n bad \"$@\" && exit 1
exit 0
";
const MEND: &str = "
echo \"$*\" >>\"$top/mend.log\"
for file in \"$@\"; do
	text=$(<\"$file\")
	printf '%s\\n' \"${text//bad/good}\" >\"$file\"
done
";

fn project() -> Project {
	let project = Project::new(SETTING);
	project.tool("tidy", TIDY);
	project.tool("word", WORD);
	project.tool("mend", MEND);
	project
}

fn text(project: &Project, name: &str) -> String {
	fs::read_to_string(project.root().join(name)).unwrap()
}

#[test]
fn repair_mends_every_kind_and_judges_the_result() {
	let project = project();
	project.write("a.txt", "bad\n");
	project.write("b.txt", "good\n");
	project.write("a.tidy", "a  b\n");
	project.write("a.md", "no end");

	assert_snapshot!("before_repair", project.shown(&["run", "--jobs", "1"]));
	assert_snapshot!("repaired", project.shown(&["run", "fix"]));
	assert_eq!(text(&project, "a.txt"), "good\n");
	assert_eq!(text(&project, "a.tidy"), "a b\n");
	assert_eq!(text(&project, "a.md"), "no end\n");
	assert_eq!(
		fs::read_to_string(project.path("mend.log")).unwrap(),
		"a.txt\n"
	);
	assert_snapshot!("nothing_to_repair", project.shown(&["run", "fix"]));
}

#[test]
fn repair_never_touches_the_index() {
	let project = project();
	project.write("a.md", "no end");
	project.git(&["add", "a.md"]);

	assert_eq!(project.code(&["run", "fix"]), 0_i32);
	assert_eq!(project.blob(":a.md"), "no end");
}

#[test]
fn repair_that_does_not_mend_ends_red() {
	let project = project();
	project.tool("mend", "echo cannot; exit 3");
	project.write("a.txt", "bad\n");

	assert_snapshot!("not_repaired", project.shown(&["run", "fix"]));
}

#[test]
fn repair_of_the_index_is_refused() {
	assert_snapshot!("repair_staged", project().shown(&["run", "fix", "staged"]));
}
