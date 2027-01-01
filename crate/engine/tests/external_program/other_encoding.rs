use std::fs;

use crate::project::Project;
use crate::started::Started;

const ATTRIBUTE: &str = "*.wide text working-tree-encoding=UTF-16LE\n";
const CONFLICT: &str = "<<<<<<< a\n=======\n>>>>>>> b\n";
const FORMAT: &str = "[check.tidy]\nformat = [\"tidy\"]\nfile = [\"*.wide\"]\ninput = []\n";
const SETTING: &str = "preset = [\"final-newline\", \"merge-conflict\", \"trailing-space\"]\n";
const TIDY: &str = "
for file in \"$@\"; do
	printf 'tidy\\n' >\"$file\"
done
";

fn project(setting: &str, text: &str) -> Project {
	let project = Project::new(setting);
	project.write(".gitattributes", ATTRIBUTE);
	project.commit("attribute");
	fs::write(project.root().join("a.wide"), wide(text)).unwrap();
	project
}

fn wide(text: &str) -> Vec<u8> {
	text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[test]
fn verdict_of_another_encoding_is_the_same_in_every_order() {
	for (text, code) in [("a \nno end", 0_i32), (CONFLICT, 1_i32)] {
		for order in [["full", "staged"], ["staged", "full"]] {
			let project = project(SETTING, text);
			assert_eq!(project.code(&["run", "full"]), code, "untracked: {text}");
			project.git(&["add", "--all"]);
			for target in order {
				let shown = project.shown(&["run", target]);
				assert!(
					shown.ends_with(&format!("exit Some({code})\n")),
					"{order:?} {target}: {shown}"
				);
				assert!(!shown.contains("--fix"), "{order:?} {target}: {shown}");
			}
		}
	}
}

#[test]
fn file_of_another_encoding_is_never_written_and_the_reason_is_told() {
	let project = project(&format!("{SETTING}{FORMAT}"), "a \n");
	project.tool("tidy", TIDY);
	project.git(&["add", "--all"]);
	let staged = project.shown(&["run", "staged"]);
	assert!(!staged.contains("--fix"), "{staged}");

	let repaired = project.shown(&["run", "fix"]);

	assert!(
		repaired.contains(
			"a.wide: not repaired: git stores it in another encoding (working-tree-encoding) than tidy would write"
		),
		"{repaired}"
	);
	assert_eq!(
		fs::read(project.root().join("a.wide")).unwrap(),
		wide("a \n")
	);
}

#[test]
fn file_of_another_encoding_that_came_during_a_run_is_judged_as_git_stores_it() {
	let project = Project::new(
		"[check.first]\ncommand = [\"first\"]\ninput = [\"k.txt\"]\n\n[check.merge-conflict]\nafter = [\"first\"]\n",
	);
	project.tool(
		"first",
		"if mkdir \"$top/first\"; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi",
	);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project.write(".gitattributes", ATTRIBUTE);
	project.write("k.txt", "k\n");
	project.commit("attribute");
	project.write("b.txt", "b\n");
	let run = Started::new(&project, "run", &["run", "full"]);
	drop(fs::read(project.path("started")).unwrap());
	fs::write(project.root().join("a.wide"), wide(CONFLICT)).unwrap();
	project.write("b.txt", "c\n");
	fs::write(project.path("gate"), "go\n").unwrap();

	let shown = project.masked(&run.end());

	assert!(shown.contains("a.wide"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
}
