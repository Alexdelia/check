use std::fs;

use insta::assert_snapshot;

use crate::project::Project;

const ROW_COUNT: usize = 3;
const ROW_LENGTH: usize = 3;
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

fn with_sorted_row(shown: &str) -> String {
	let line_list: Vec<&str> = shown.lines().collect();
	let (row_list, rest) = line_list.split_at(ROW_COUNT * ROW_LENGTH);
	let mut sorted_list: Vec<&[&str]> = row_list.chunks(ROW_LENGTH).collect();
	sorted_list.sort_unstable();
	let mut name_list: Vec<&str> = rest[1].split(' ').collect();
	name_list[3..].sort_unstable();
	let total = name_list.join(" ");
	[
		sorted_list.concat().as_slice(),
		&rest[..1],
		&[total.as_str()],
		&rest[2..],
		&[""],
	]
	.concat()
	.join("\n")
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

	assert_snapshot!("before_repair", with_sorted_row(&project.shown(&["run"])));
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
