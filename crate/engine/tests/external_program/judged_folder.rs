use std::fs;

use crate::project::Project;

const HELP: &str = "help: 'exclude' does not reach inside of a judged folder: leave these files out or allow the finding, in the configuration of the tool or in the file itself\n";
const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\nfix = [\"repair\"]\nmarker = \"app.toml\"\nparser = \"gcc\"\nhint = \"read the guide\"\n";
const WARNING: &str = "warning: check.toml:8: check.a: 'one/gen/' in 'exclude' takes no judged folder away: take it out, leave the files out or allow their findings in the configuration of the tool or in the file itself\n";
const TOOL: &str = "
for file in src/b.txt gen/a.txt; do
	if [ -e \"$file\" ] && ! grep --quiet \"$file\" app.toml && grep --quiet bad \"$file\"; then
		echo \"$file:1: error: bad\"
		code=1
	fi
done
exit \"${code:-0}\"
";

fn project(exclude: &str) -> Project {
	let project = Project::new(&format!("{SETTING}exclude = [\n\"{exclude}\"]\n"));
	project.tool("tool", TOOL);
	project.tool("repair", "echo good >gen/a.txt");
	project.write("one/app.toml", "");
	project.write("one/gen/a.txt", "bad\n");
	project.write("one/src/b.txt", "good\n");
	project
}

#[test]
fn red_tool_is_red_and_its_help_names_the_way_out() {
	let project = project("one/gen/");
	for _ in 0_i32..2_i32 {
		let shown = project.shown(&["run", "full"]);
		assert!(shown.contains("KO "), "{shown}");
		assert!(shown.contains(HELP), "{shown}");
		assert!(!shown.contains("guide"), "{shown}");
		assert_eq!(shown.matches(WARNING).count(), 1, "{shown}");
	}
	project.write("one/src/b.txt", "bad\n");
	let other = project.shown(&["run", "full"]);
	assert!(other.contains("help: read the guide\n"), "{other}");
	assert!(!other.contains(HELP), "{other}");

	project.write("one/src/b.txt", "good\n");
	project.write("one/app.toml", "gen/a.txt\n");
	project.write("check.toml", SETTING);
	let followed = project.shown(&["run", "full"]);
	assert!(followed.contains("OK "), "{followed}");
	assert!(!followed.contains("warning"), "{followed}");
}

#[test]
fn tool_that_fails_without_a_finding_keeps_its_hint() {
	let setting = SETTING.replace("parser = \"gcc\"\n", "");
	for exclude in [
		"exclude = [\"one\", \"!one/gen/\"]\n",
		"exclude = [{ regex = '^one$' }]\n",
	] {
		for whole in [format!("{setting}{exclude}"), format!("{exclude}{setting}")] {
			let project = project("one/gen/");
			project.write("check.toml", &whole);
			project.tool("tool", "echo 'config error: unknown key x'; exit 2");
			let shown = project.shown(&["run", "full"]);
			assert!(
				shown.contains("error: one: config error"),
				"{whole} {shown}"
			);
			assert!(shown.contains("help: read the guide\n"), "{whole} {shown}");
		}
	}
}

#[test]
fn folder_that_stays_is_answered_from_the_store_when_exclude_changes() {
	let setting =
		"[check.a]\ncommand = [\"tool\"]\nmarker = \"app.toml\"\ninput = [\"one/\", \"two/\"]\n";
	let project = Project::new(setting);
	project.tool("tool", "basename \"$PWD\" >>\"$top/run.log\"");
	for folder in ["one", "two", "three"] {
		project.write(&format!("{folder}/app.toml"), "");
		project.write(&format!("{folder}/gen/a.txt"), "");
	}
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("run.log"), 3);
	for whole in [
		format!("{setting}exclude = [\"three/\"]\n"),
		format!("{setting}exclude = [\"three/\", \"two/gen/\"]\n"),
		format!("{setting}exclude = [{{ regex = '^three/' }}, \"one/gen/\"]\n"),
		format!("exclude = [\"three/\", \"!three/b\"]\n{setting}"),
		setting.to_owned(),
	] {
		project.write("check.toml", &whole);
		assert_eq!(project.code(&["run", "full"]), 0_i32, "{whole}");
		assert_eq!(project.line_count("run.log"), 3, "{whole}");
	}
}

#[test]
fn excluded_folder_is_taken_away_without_a_warning() {
	let project = project("one/");
	project.write("two/app.toml", "");
	let shown = project.shown(&["run", "full"]);
	assert!(shown.contains("OK "), "{shown}");
	assert!(!shown.contains("warning"), "{shown}");
}

#[test]
fn repair_of_the_tool_runs_as_by_hand() {
	let project = project("one/gen/");
	assert_eq!(project.code(&["run", "full", "fix"]), 0_i32);
	assert_eq!(
		fs::read_to_string(project.root().join("one/gen/a.txt")).unwrap(),
		"good\n"
	);
}
