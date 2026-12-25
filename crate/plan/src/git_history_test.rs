use std::iter;
use std::path::PathBuf;

use crate::check_survey::CheckSurvey;
use crate::git_history::reads_history;
use crate::survey::Survey;
use crate::test_support::bench::Bench;

const HISTORY: &str = "history:\n\tgit log\n";
const LISTING: &str = "listing:\n\tls .gitignore digit\n";

fn is_read(argv: &str, file_list: &[(&str, &str)]) -> bool {
	let setting = format!("[check.a]\ncommand = [{argv}]\n");
	let bench = Bench::new(&setting, file_list);
	let workspace = bench.workspace();
	let survey = Survey::new(workspace.view(), &workspace.project.exclude);
	let check = &workspace.project.check_list[0];
	let named: Option<&PathBuf> = None;
	reads_history(
		&CheckSurvey::new(check, &survey).unwrap(),
		named.into_iter().chain(iter::empty()),
	)
}

#[test]
fn recipe_file_of_a_named_runner_reads_history() {
	for (argv, name) in [
		("\"make\", \"-s\", \"history\"", "Makefile"),
		("\"make\", \"history\"", "makefile"),
		("\"gmake\", \"history\"", "GNUmakefile"),
		("\"make\", \"-C\", \"sub\", \"history\"", "sub/Makefile"),
		("\"make\", \"history\"", "part/history.mk"),
		("\"bash\", \"-c\", \"make -s history\"", "Makefile"),
		("\"just\", \"history\"", "justfile"),
		("\"just\", \"history\"", ".justfile"),
		("\"just\", \"history\"", "part/history.just"),
		("\"task\", \"history\"", "Taskfile.yml"),
		("\"rake\", \"history\"", "Rakefile"),
	] {
		assert!(is_read(argv, &[(name, HISTORY)]), "{argv} {name}");
		assert!(!is_read(argv, &[(name, LISTING)]), "{argv} {name}");
	}
}

#[test]
fn recipe_file_of_another_runner_says_nothing() {
	assert!(!is_read("\"just\", \"history\"", &[("Makefile", HISTORY)]));
	assert!(!is_read("\"tool\", \"history\"", &[("Makefile", HISTORY)]));
	assert!(!is_read(
		"\"remake\", \"history\"",
		&[("Makefile", HISTORY)]
	));
}

#[test]
fn only_the_scripts_of_a_package_file_count() {
	let repository = "{\"repository\": {\"type\": \"git\"}, \"scripts\": {\"lint\": \"eslint\"}}";
	let script = "{\"scripts\": {\"lint\": \"git log | grep wip\"}}";
	for runner in ["npm", "pnpm", "yarn"] {
		let argv = format!("\"{runner}\", \"run\", \"lint\"");
		assert!(!is_read(&argv, &[("package.json", repository)]));
		assert!(is_read(&argv, &[("package.json", script)]));
		assert!(is_read(&argv, &[("package.json", "{ broken git")]));
	}
}
