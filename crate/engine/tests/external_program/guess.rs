use insta::assert_snapshot;

use crate::project::Project;

const SETTING: &str = "[check.lint]\ncommand = [\"tool\"]\ninput = [\"**\"]\n";
const FULL: [&str; 2] = ["run", "full"];

fn project(body: &str) -> Project {
	let project = Project::new(SETTING);
	project.write("src/a.txt", "one\n");
	project.write("src/b.txt", "two\n");
	project.commit("two files");
	project.tool("tool", &format!("echo run >>\"$top/count\"\n{body}"));
	project
}

#[test]
fn place_in_an_output_nobody_declared_is_shown_like_a_finding() {
	let project = project(concat!(
		"echo 'src/a.txt:1:2: error: odd one [E12]'\n",
		"echo 'b.txt(1): warning W3: odd two'\n",
		"echo 'gone.txt:1: error: odd three'\n",
		"echo 'http://host:80/src/a.txt:1 is fine'\n",
		"exit 1",
	));
	assert_snapshot!("place", project.shown(&FULL));
}

#[test]
fn failure_with_a_guess_is_never_stored() {
	let project = project("echo 'src/a.txt:1:2: error: odd'; exit 1");
	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.line_count("count"), 2);
}

#[test]
fn place_never_fails_a_check_that_passed() {
	let project = project("echo 'src/a.txt:1:2: error: odd'");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("count"), 1);
}

#[test]
fn document_in_the_output_of_a_passed_check_is_told_with_its_parser() {
	let body = "for n in 1 2 3; do echo \"::error file=src/a.txt,line=$n::odd\"; done";
	let shown = project(body).shown(&FULL);
	assert!(
		shown.contains(concat!(
			"warning: lint passed, but its output holds 3 findings\n",
			"help: [check.lint] parser = \"github\" makes them count\n",
		)),
		"{shown}"
	);
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
}

#[test]
fn variable_kept_from_the_check_is_still_told_beside_a_guess() {
	let mut project = project("echo 'src/a.txt:1: error: SECRET_PLACE is not set'; exit 1");
	project.set("SECRET_PLACE", "x");
	let shown = project.shown(&FULL);
	assert!(
		shown.contains("SECRET_PLACE is set in your shell but not passed"),
		"{shown}"
	);
}

#[test]
fn single_guess_in_a_long_output_is_shown_with_its_place() {
	let shown =
		project("echo start; echo 'src/a.txt:1:2: error: odd'; echo end; exit 1").shown(&FULL);
	assert!(shown.contains("\nerror: src/a.txt:1:2: odd\n"), "{shown}");
	assert!(!shown.contains("start"), "{shown}");
}

#[test]
fn error_line_no_place_holds_is_shown_below_the_places() {
	let project = project(concat!(
		"echo 'src/a.txt:1:2: warning: odd one'\n",
		"echo 'error: cannot reach the database'\n",
		"exit 1",
	));
	assert_snapshot!("beside", project.shown(&FULL));
}

#[test]
fn only_place_of_a_scoped_run_is_shown_whatever_is_left_out() {
	let project = project(concat!(
		"echo 'src/a.txt:1:2: error: odd one'\n",
		"echo 'gone.txt:1: error: odd two'\n",
		"exit 1",
	));
	project.write("src/b.txt", "changed\n");
	let shown = project.shown(&["run"]);
	assert!(
		shown.contains("\nerror: src/a.txt:1:2: odd one\n"),
		"{shown}"
	);
	assert!(shown.contains("warning: +1 more in the log\n"), "{shown}");
	assert!(!shown.contains("not touched"), "{shown}");
}

#[test]
fn what_is_left_out_of_many_files_is_told_once() {
	let project = Project::new(SETTING);
	for number in 1_i32..=23_i32 {
		project.write(&format!("src/{number}.txt"), "one\n");
	}
	project.commit("many files");
	project.tool(
		"tool",
		concat!(
			"for n in $(seq 1 23); do\n",
			"echo \"src/$n.txt:1: error: odd $n\"\n",
			"echo \"gone$n.txt:1: error: odd $n\"\n",
			"done\n",
			"exit 1",
		),
	);
	let shown = project.shown(&FULL);
	assert_eq!(shown.matches("\nerror: src/").count(), 23, "{shown}");
	assert_eq!(shown.matches("more in the log").count(), 1, "{shown}");
	assert!(shown.contains("warning: +23 more in the log\n"), "{shown}");
}
