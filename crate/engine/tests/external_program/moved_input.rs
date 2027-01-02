use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use insta::assert_snapshot;

use crate::project::Project;
use crate::started::Started;

const FILE_UNIT: &str =
	"[check.a]\ncommand = [\"gated\"]\nfile = [\"*.txt\"]\ninput = []\nbatch = true\n";
const FULL: [&str; 2] = ["run", "full"];
const GATED: &str = r#"
printf '%s|%s\n' "$PWD" "$*" >>"$top/gated.log"
if mkdir "$top/first" 2>/dev/null; then
	echo go >"$top/started"
	read -r _ <"$top/gate"
fi
! grep --quiet --recursive --include='*.txt' bad "${@:-.}"
"#;
const PROJECT_UNIT: &str = "[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\nstage = \"commit\"\n";

fn gated_project(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("gated", GATED);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project
}

fn code_when_moved(project: &Project, argument_list: &[&str], change: &dyn Fn()) -> i32 {
	let run = Started::new(project, "run", argument_list);
	drop(fs::read(project.path("started")).unwrap());
	change();
	fs::write(project.path("gate"), "go\n").unwrap();
	let captured = run.end();
	captured
		.code
		.unwrap_or_else(|| panic!("{shown}", shown = project.masked(&captured)))
}

fn log(project: &Project) -> String {
	fs::read_to_string(project.path("gated.log"))
		.unwrap()
		.replace(project.root().to_str().unwrap(), "WORK")
}

#[test]
fn edit_during_the_hook_never_turns_a_red_commit_green() {
	let project = gated_project(PROJECT_UNIT);
	project.write("a.txt", "bad\n");
	project.git(&["add", "a.txt"]);

	let code = code_when_moved(&project, &["hook", "pre-commit"], &|| {
		project.write("a.txt", "good\n");
	});

	assert_eq!(code, 1_i32, "{log}", log = log(&project));
	let place_list: Vec<bool> = log(&project).lines().map(|line| line == "WORK|").collect();
	assert_eq!(place_list, [true, false]);
}

#[test]
fn edit_during_the_run_never_turns_a_red_commit_green() {
	for argument_list in [
		["run", "full", "--commit", "HEAD"].as_slice(),
		&["run", "full", "staged"],
	] {
		let project = gated_project(PROJECT_UNIT);
		project.write("a.txt", "bad\n");
		project.commit("bad");

		let code = code_when_moved(&project, argument_list, &|| {
			project.write("a.txt", "good\n");
		});

		assert_eq!(code, 1_i32, "{argument_list:?} {log}", log = log(&project));
	}
}

#[test]
fn edit_during_the_run_is_judged_too() {
	let project = gated_project(PROJECT_UNIT);
	project.write("a.txt", "good\n");

	let code = code_when_moved(&project, &FULL, &|| project.write("a.txt", "bad\n"));

	assert_eq!(code, 1_i32);
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn repair_during_the_run_is_judged_too_and_stored() {
	let project = gated_project(PROJECT_UNIT);
	project.write("a.txt", "bad\n");

	let code = code_when_moved(&project, &FULL, &|| project.write("a.txt", "good\n"));

	assert_eq!(code, 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn input_that_appears_during_the_run_is_judged_too() {
	let project = gated_project(PROJECT_UNIT);
	project.write("a.txt", "good\n");

	let code = code_when_moved(&project, &FULL, &|| project.write("b.txt", "bad\n"));

	assert_eq!(code, 1_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn only_the_file_that_moved_is_judged_again() {
	let project = gated_project(FILE_UNIT);
	project.write("a.txt", "good\n");
	project.write("b.txt", "good\n");

	let code = code_when_moved(&project, &FULL, &|| project.write("b.txt", "bad\n"));

	assert_eq!(code, 1_i32);
	let asked_count = |name: &str| {
		log(&project)
			.lines()
			.filter(|line| line.contains(name))
			.count()
	};
	assert_eq!([asked_count("a.txt"), asked_count("b.txt")], [2, 3]);
	project.write("b.txt", "good again\n");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!([asked_count("a.txt"), asked_count("b.txt")], [2, 4]);
}

#[test]
fn file_removed_during_the_run_is_judged_no_more() {
	let project = gated_project(FILE_UNIT);
	project.write("a.txt", "good\n");
	project.write("b.txt", "bad\n");

	let code = code_when_moved(&project, &FULL, &|| {
		fs::remove_file(project.root().join("b.txt")).unwrap();
	});

	assert_eq!(code, 0_i32);
	assert_eq!(project.line_count("gated.log"), 1);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 1);
}

#[test]
fn name_of_any_byte_that_moves_is_judged_again() {
	for name in [
		b"a b.txt".as_slice(),
		b"line\nend.txt",
		b"not \xff utf8.txt",
	] {
		let project = gated_project(PROJECT_UNIT);
		let path = project.root().join(OsStr::from_bytes(name));
		fs::write(&path, "good\n").unwrap();

		let code = code_when_moved(&project, &FULL, &|| fs::write(&path, "bad\n").unwrap());

		assert_eq!(code, 1_i32, "{name:?}");
	}
}

#[test]
fn edit_that_is_put_back_during_the_run_costs_1_more_run() {
	let project = gated_project(PROJECT_UNIT);
	project.write("a.txt", "good\n");

	let code = code_when_moved(&project, &FULL, &|| {
		project.write("a.txt", "other\n");
		project.write("a.txt", "good\n");
	});

	assert_eq!(code, 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn input_that_the_check_writes_again_costs_1_more_run_and_then_nothing() {
	let project = Project::new(PROJECT_UNIT);
	project.tool(
		"gated",
		"echo run >>\"$top/gated.log\"; text=$(<a.txt); printf '%s\\n' \"$text\" >a.txt",
	);
	project.write("a.txt", "a\n");

	assert_eq!(project.shown(&FULL), "OK 1|0/1 TIME\nexit Some(0)\n");
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
	project.write("a.txt", "b\n");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
}

#[test]
fn input_that_the_check_makes_itself_is_judged_and_stored() {
	let project = Project::new(PROJECT_UNIT);
	project.tool(
		"gated",
		"echo run >>\"$top/gated.log\"; echo made >made.txt",
	);
	project.write("a.txt", "a\n");

	assert_eq!(project.code(&FULL), 0_i32);
	let first = project.line_count("gated.log");
	assert!(first <= 3, "{first}");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), first);
}

#[test]
fn input_that_keeps_changing_is_no_pass() {
	let project = Project::new(PROJECT_UNIT);
	project.tool(
		"gated",
		"echo run >>\"$top/gated.log\"; echo more >>a.txt; echo more >>\"b c.txt\"",
	);
	project.write("a.txt", "a\n");
	project.write("b c.txt", "b\n");

	assert_snapshot!("keeps_changing", project.shown(&FULL));
	assert_eq!(project.line_count("gated.log"), 3);
	assert_eq!(project.code(&FULL), 1_i32);
	assert_eq!(project.line_count("gated.log"), 6);
}

#[test]
fn rule_that_moves_during_the_run_judges_the_stored_files_again() {
	let project = gated_project(
		"[check.a]\ncommand = [\"gated\"]\nfile = [\"*.txt\"]\ninput = [\"rule\"]\nbatch = true\n",
	);
	project.tool(
		"gated",
		r#"
printf '%s\n' "$*" >>"$top/gated.log"
if [ -e "$top/armed" ] && mkdir "$top/first" 2>/dev/null; then
	echo go >"$top/started"
	read -r _ <"$top/gate"
fi
! grep --quiet --file=rule "$@"
"#,
	);
	project.write("rule", "bad\n");
	project.write("a.txt", "strict\n");
	project.write("b.txt", "good\n");
	assert_eq!(project.code(&FULL), 0_i32);

	fs::write(project.path("armed"), "").unwrap();
	project.write("b.txt", "good again\n");
	let code = code_when_moved(&project, &FULL, &|| project.write("rule", "strict\n"));

	assert_eq!(code, 1_i32, "{log}", log = log(&project));
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn rule_that_moves_during_the_run_clears_the_stored_failures() {
	let project = gated_project(
		"[check.a]\ncommand = [\"gated\"]\nfile = [\"*.txt\"]\ninput = [\"rule\"]\nbatch = true\nparser = \"gcc\"\n",
	);
	project.tool(
		"gated",
		r#"
if [ -e "$top/armed" ] && mkdir "$top/first" 2>/dev/null; then
	echo go >"$top/started"
	read -r _ <"$top/gate"
fi
code=0
for file in "$@"; do
	if grep --quiet --file=rule "$file"; then echo "$file:1:1: error: it is bad"; code=1; fi
done
exit "$code"
"#,
	);
	project.write("rule", "strict\n");
	project.write("a.txt", "strict\n");
	project.write("b.txt", "good\n");
	assert_eq!(project.code(&FULL), 1_i32);

	fs::write(project.path("armed"), "").unwrap();
	project.write("b.txt", "good again\n");
	let code = code_when_moved(&project, &FULL, &|| project.write("rule", "bad\n"));

	assert_eq!(code, 0_i32);
}
