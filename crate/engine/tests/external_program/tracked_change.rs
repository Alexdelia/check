use std::fs;

use insta::assert_snapshot;

use crate::project::Project;
use crate::started::Started;

const FULL: [&str; 2] = ["run", "full"];
const INDEX: &str = "[check.index]\ncommand = [\"index\"]\nmarker = \"check.toml\"\ninput = [\"*.md\"]\nstage = \"commit\"\n";
const INDEX_TOOL: &str = "echo run >>\"$top/index.log\"; printf '%s\\n' *.md >index.txt";
const TWO: &str = "[check.index]\ncommand = [\"index\"]\nmarker = \"check.toml\"\ninput = [\"*.md\"]\n\n[check.other]\ncommand = [\"other\"]\nmarker = \"check.toml\"\ninput = [\"*.md\"]\n";

fn index_project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("index", INDEX_TOOL);
	project.write("a.md", "a\n");
	project.write("index.txt", "a.md\n");
	project.commit("index");
	project.write("b.md", "b\n");
	project
}

fn staged(project: &Project) {
	project.git(&["add", "b.md"]);
}

#[test]
fn check_that_changes_a_tracked_file_is_red_in_each_kind_of_run() {
	for argument_list in [
		["run", "full"].as_slice(),
		&["run", "full", "staged"],
		&["hook", "pre-commit"],
	] {
		let project = index_project(INDEX);
		staged(&project);
		let shown = project.shown(argument_list);

		assert!(shown.contains("index.txt"), "{argument_list:?} {shown}");
		assert!(
			shown.ends_with("exit Some(1)\n"),
			"{argument_list:?} {shown}"
		);
	}
}

#[test]
fn check_that_changes_a_tracked_file_is_told_with_the_names() {
	let project = index_project(INDEX);
	staged(&project);

	assert_snapshot!("worktree", project.shown(&FULL));
	assert_eq!(project.line_count("index.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
}

#[test]
fn check_that_changes_a_tracked_file_in_a_snapshot_runs_once() {
	let project = index_project(INDEX);
	project.commit("stale");
	project.write("c.md", "c\n");

	assert_snapshot!(
		"snapshot",
		project.shown(&["run", "full", "--commit", "HEAD"])
	);
	assert_eq!(project.line_count("index.log"), 1);
	assert_eq!(
		fs::read_to_string(project.root().join("index.txt")).unwrap(),
		"a.md\n"
	);
}

#[test]
fn check_beside_the_one_that_changes_a_tracked_file_is_green() {
	for argument_list in [
		["run", "full", "--jobs", "4"].as_slice(),
		&["run", "full", "--jobs", "4", "--commit", "HEAD"],
	] {
		let project = index_project(TWO);
		project.tool("other", "echo run >>\"$top/other.log\"");
		project.commit("stale");
		project.write("c.md", "c\n");
		let shown = project.shown(argument_list);

		assert!(shown.contains("KO index "), "{shown}");
		assert!(!shown.contains("KO other"), "{shown}");
		assert!(shown.contains("KO 1|1/2"), "{shown}");
	}
}

#[test]
fn tracked_file_that_somebody_else_changes_costs_1_more_run_and_1_warning() {
	let project = Project::new(
		"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"*.md\"]\n",
	);
	project.tool(
		"gated",
		"echo run >>\"$top/gated.log\"; if mkdir \"$top/first\"; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi",
	);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project.write("a.md", "a\n");
	project.write("note.txt", "a\n");
	project.commit("note");
	let run = Started::new(&project, "run", &FULL);
	drop(fs::read(project.path("started")).unwrap());
	project.write("note.txt", "b\n");
	fs::write(project.path("gate"), "go\n").unwrap();
	let captured = run.end();

	assert_snapshot!("somebody_else", project.masked(&captured));
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn help_for_a_file_written_in_each_run_ends_the_failure() {
	for (place, setting) in [
		("one/out.txt", "marker = \"m.ini\"\n"),
		(
			"one/out.txt",
			"marker = \"m.ini\"\ninput = [\"*.ini\", \"*.txt\"]\n",
		),
		("one/out.txt", "marker = \"m.ini\"\ninput = [\"*.ini\"]\n"),
		("out.txt", "file = [\"m.ini\"]\ninput = []\n"),
		("out.txt", "file = [\"m.ini\"]\ninput = [\"*.txt\"]\n"),
	] {
		let whole = format!("[check.a]\ncommand = [\"writes\"]\n{setting}");
		let project = Project::new(&whole);
		project.tool("writes", "cat *.txt; echo more >>out.txt");
		project.write("one/m.ini", "a\n");
		project.write(place, "a\n");
		project.commit("output");
		let shown = project.shown(&FULL);
		let (_, advice) = shown
			.lines()
			.find_map(|line| line.strip_prefix("help: ")?.split_once(", or "))
			.unwrap_or_else(|| panic!("{shown}"));
		let key = advice.split('=').next().unwrap();
		let kept: Vec<&str> = whole
			.lines()
			.filter(|line| !line.starts_with(key))
			.collect();
		project.write(
			"check.toml",
			&format!("{kept}\n{advice}\n", kept = kept.join("\n")),
		);
		project.commit("advice");

		let followed = project.shown(&FULL);
		assert!(followed.starts_with("OK 1|0/1"), "{advice} {followed}");
		let again = project.shown(&FULL);
		assert!(again.contains("CACHE 1"), "{advice} {again}");
	}
}

#[test]
fn exclude_does_not_allow_a_check_by_folder_to_write_a_tracked_file() {
	for setting in [
		INDEX.to_owned(),
		format!("exclude = [\"index.txt\"]\n\n{INDEX}"),
		format!("{INDEX}exclude = [\"index.txt\"]\n"),
	] {
		for argument_list in [&FULL[..], &["run", "full", "staged"]] {
			let project = index_project(&setting);
			staged(&project);
			let shown = project.shown(argument_list);

			assert!(
				shown.contains("it changed index.txt, which git tracks"),
				"{setting} {shown}"
			);
			assert!(shown.ends_with("exit Some(1)\n"), "{setting} {shown}");
		}
	}
}

#[test]
fn file_taken_away_from_the_check_may_be_written() {
	let by_file = INDEX.replace("marker = \"check.toml\"\ninput", "input = []\nfile");
	for (setting, count) in [
		(INDEX.replace("\"*.md\"", "\"*.md\", \"!index.txt\""), 1),
		(format!("exclude = [\"index.txt\"]\n\n{by_file}"), 2),
		(format!("{by_file}exclude = [\"index.txt\"]\n"), 2),
	] {
		let project = index_project(&setting);
		staged(&project);

		assert_eq!(project.code(&FULL), 0_i32, "{setting}");
		assert_eq!(project.line_count("index.log"), count, "{setting}");
	}
}

#[test]
fn file_that_git_does_not_track_may_be_written() {
	let project = Project::new(INDEX);
	project.tool("index", INDEX_TOOL);
	project.write("a.md", "a\n");

	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("index.log"), 1);
}

#[test]
fn check_that_deletes_or_renames_a_tracked_file_is_red() {
	for (body, case) in [
		("rm -f index.txt", "delete"),
		(
			"if [ -f index.txt ]; then mv index.txt index2.txt; fi",
			"rename",
		),
	] {
		for argument_list in [&FULL[..], &["run", "full", "staged"]] {
			let project = index_project(INDEX);
			project.tool("index", body);
			staged(&project);
			let shown = project.shown(argument_list);

			assert!(
				shown.contains("index.txt, which git tracks"),
				"{case} {shown}"
			);
			assert!(shown.ends_with("exit Some(1)\n"), "{case} {shown}");
		}
	}
}

#[test]
fn check_whose_tracked_file_is_gone_is_told_with_the_way_back() {
	let project = index_project(INDEX);
	project.tool("index", "rm -f index.txt");

	assert_snapshot!("gone", project.shown(&FULL));
}
