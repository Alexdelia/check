use std::fs;

use crate::hook_project::{commit, hook};
use crate::project::{Project, engine_program};

const HARD: &str = "old/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!";
const SETTING: &str = "
exclude = [{ regex = '^old/(?:(a|aa)+\\1x|a)' }]

[check.final-newline]

[check.spell]
command = [\"spell\"]
fix = [\"spell\", \"--write\"]
file = [\"*.txt\", \"old/\"]
input = []

[check.tidy]
format = [\"tidy\"]
file = [\"*.txt\", \"old/\"]
input = []
";
const SPELL: &str = "
[[ $1 == --write ]] && is_writing=1 && shift
code=0
for file in \"$@\"; do
	text=$(<\"$file\")
	[[ $text == *teh* ]] || continue
	if [[ -v is_writing ]]; then
		printf '%s\\n' \"${text/teh/the}\" >\"$file\"
	else
		printf '%s:1: teh\\n' \"$file\"
		code=1
	fi
done
exit $code
";
const TEXT: &str = "teh  b";
const TIDY: &str = "
for file in \"$@\"; do
	text=$(<\"$file\")
	printf '%s\\n' \"${text//  / }\" >\"$file\"
done
";
const WARNING: &str = "such a file is judged and never repaired";

fn project() -> Project {
	let project = Project::new(SETTING);
	project.tool("spell", SPELL);
	project.tool("tidy", TIDY);
	project.write(HARD, TEXT);
	project.write("a.txt", TEXT);
	project.git(&["add", "--all"]);
	project
}

#[test]
fn file_a_regex_gives_up_on_is_judged_and_never_written() {
	let project = project();

	let repaired = project.shown(&["run", "fix"]);
	let judged = project.shown(&["run", "full"]);

	for shown in [&repaired, &judged] {
		assert!(shown.contains(WARNING), "{shown}");
		assert!(shown.contains(HARD), "{shown}");
		assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	}
	assert!(!judged.contains("--fix repairs"), "{judged}");
	let read = |name: &str| fs::read_to_string(project.root().join(name)).unwrap();
	assert_eq!(read(HARD), TEXT, "{repaired}");
	assert_eq!(read("a.txt"), "the b\n", "{repaired}");
}

#[test]
fn commit_never_writes_a_file_a_regex_gives_up_on() {
	let project = project();
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = engine_program().display()
		),
	);

	let committed = commit(&project, &[]);

	let shown = project.masked(&committed);
	assert!(shown.contains(WARNING), "{shown}");
	assert_eq!(project.blob(&format!(":{HARD}")), TEXT, "{shown}");
}
