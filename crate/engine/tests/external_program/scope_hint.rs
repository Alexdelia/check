use crate::project::Project;

const SETTING: &str = "
[check.late]
command = [\"word\"]
file = [\"*.txt\"]
input = []
stage = \"manual\"

[check.word]
command = [\"word\"]
file = [\"*.txt\"]
fix = [\"mend\"]
input = []
";
const WORD: &str = "grep -n bad \"$@\" && exit 1; exit 0";
const MEND: &str = "
for file in \"$@\"; do
	text=$(<\"$file\")
	printf '%s\\n' \"${text//bad/good}\" >\"$file\"
done
";

fn project() -> Project {
	let project = Project::new(SETTING);
	project.tool("word", WORD);
	project.tool("mend", MEND);
	project.write("a.txt", "bad\n");
	project
}

fn hint(shown: &str) -> Vec<&str> {
	shown
		.lines()
		.filter(|line| line.contains("check --"))
		.collect()
}

fn command<'shown>(shown: &'shown str, end: &str) -> Vec<&'shown str> {
	hint(shown)
		.iter()
		.find_map(|line| line.split_once("check ")?.1.split_once(end))
		.map_or_else(
			|| panic!("no '{end}' in {shown}"),
			|(command, _)| command.split(' ').collect(),
		)
}

fn engine_word<'word>(word_list: &[&'word str]) -> Vec<&'word str> {
	let mut engine_list = vec!["run"];
	for word in word_list {
		match *word {
			"--fix" | "--full" | "--staged" => engine_list.push(word.trim_start_matches('-')),
			_ => engine_list.push(word),
		}
	}
	engine_list
}

#[test]
fn repair_hint_repeats_the_scope_and_does_what_it_says() {
	for (argument_list, wanted) in [
		(&["run", "full"][..], "--full --fix"),
		(&["run", "--file", "a.txt"][..], "--file a.txt --fix"),
		(&["run", "--base", "HEAD"][..], "--base HEAD --fix"),
		(
			&["run", "full", "--stage", "commit"][..],
			"--full --stage commit --fix",
		),
	] {
		let project = project();
		if argument_list.contains(&"full") {
			project.commit("bad");
			project.git(&["branch", "--force", "main"]);
		}
		let shown = project.shown(argument_list);
		let word_list = command(&shown, " repairs word");
		assert_eq!(word_list.join(" "), wanted, "{shown}");
		let repaired = project.shown(&engine_word(&word_list));
		assert!(repaired.contains("exit Some(0)"), "{repaired}");
		assert!(repaired.contains("fixed a.txt"), "{repaired}");
	}
}

#[test]
fn hint_of_the_index_names_what_repairs_the_worktree() {
	let project = project();
	project.git(&["add", "a.txt"]);
	let shown = project.shown(&["run", "staged"]);
	let word_list = command(&shown, " repairs word");
	assert!(!word_list.contains(&"--staged"), "{shown}");
	let repaired = project.shown(&engine_word(&word_list));
	assert!(repaired.contains("fixed a.txt"), "{repaired}");
}

#[test]
fn hint_of_a_commit_is_only_for_the_last_one() {
	let project = project();
	project.commit("bad");
	let last = project.shown(&["run", "--commit", "HEAD"]);
	assert!(last.contains(" repairs word"), "{last}");
	project.commit("next");
	let older = project.shown(&["run", "--commit", "HEAD~1"]);
	assert!(older.contains("KO word"), "{older}");
	assert!(!older.contains(" repairs "), "{older}");
}

#[test]
fn stored_failure_names_the_command_that_runs_it_again() {
	let project = Project::new(
		"[check.word]\ncommand = [\"word\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n",
	);
	project.tool(
		"word",
		"echo run >>\"$top/word.log\"; echo \"a.txt:1:1: error: odd\"; exit 1",
	);
	project.write("a.txt", "bad\n");
	project.commit("bad");
	project.git(&["branch", "--force", "main"]);
	drop(project.shown(&["run", "full"]));
	let stored = project.shown(&["run", "full"]);
	assert_eq!(project.line_count("word.log"), 1);
	assert_eq!(
		command(&stored, " runs it again").join(" "),
		"--full --force word"
	);
}

#[test]
fn repair_without_effect_is_not_hinted_again() {
	let project = project();
	project.tool("mend", "exit 0");
	assert!(project.shown(&["run"]).contains(" repairs word"));
	let tried = project.shown(&["run", "fix"]);
	assert!(
		tried.contains("--fix did not repair all of word"),
		"{tried}"
	);
	let next = project.shown(&["run"]);
	assert!(next.contains("KO word"), "{next}");
	assert!(!next.contains("repair"), "{next}");
	project.write("b.txt", "bad\n");
	assert!(project.shown(&["run"]).contains(" repairs word"));
}

#[test]
fn full_run_says_which_manual_checks_it_leaves_out() {
	let project = project();
	let full = project.shown(&["run", "full"]);
	assert!(full.contains("warning: not run: late (manual)\n"), "{full}");
	assert!(
		project
			.shown(&["run", "full", "plan"])
			.contains("manual late")
	);
	for argument_list in [
		&["run"][..],
		&["run", "full", "--stage", "push"][..],
		&["run", "full", "--stage", "manual"][..],
		&["run", "full", "--name", "word"][..],
	] {
		let shown = project.shown(argument_list);
		assert!(!shown.contains("(manual)"), "{argument_list:?} {shown}");
	}
}
