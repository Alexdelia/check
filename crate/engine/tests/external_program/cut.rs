use std::fs;

use crate::cargo_project::cargo_project;
use crate::project::Project;
use crate::started::{Started, is_alive, wait_until};

const CHAIN: &str = "[check.bad]\ncommand = [\"bad\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n\n[check.second]\nafter = [\"bad\"]\ncommand = [\"next\"]\nmarker = \"check.toml\"\n\n[check.third]\nafter = [\"second\"]\ncommand = [\"next\"]\nmarker = \"check.toml\"\n";
const EACH: &str =
	"[check.each]\ncommand = [\"each\", \"{file}\"]\nfile = [\"*.txt\"]\ninput = []\n";
const EACH_TOOL: &str = "
echo \"$1\" >>\"$top/each.log\"
[ -e \"$top/quick\" ] && exit 0
grep -q quick \"$1\" && exit 0
while [ -e \"$top/bin\" ]; do sleep 0.05; done
";
const ENDLESS_TEST: &str = "#[test]\nfn a_quick_one() {}\n\n#[test]\nfn a_second_one() {}\n\n#[test]\nfn doubles() {\n\tstd::fs::write(\"target/started\", \"\").unwrap();\n\tstd::thread::sleep(std::time::Duration::from_secs(60));\n}\n";
const FINDING: &str = "echo run >>\"$top/bad.log\"; echo 'a.txt:1:1: error: odd'; exit 1";
const PAIR: &str = "[check.bad]\ncommand = [\"bad\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n\n[check.slow]\ncommand = [\"slow\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n";
const SUITE: &str = "preset = [\"test\"]\n\n[check.bad]\ncommand = [\"bad\"]\nfile = [\"*.txt\"]\ninput = []\nparser = \"gcc\"\n";
const STUBBORN: &str = "
trap '' TERM
echo run >>\"$top/slow.log\"
[ -e \"$top/quick\" ] && exit 0
echo $$ >\"$top/slow.pid\"
while [ -e \"$top/bin\" ]; do sleep 0.05; done
";

const WAIT_FOR_TEST: &str =
	"for _ in {1..1200}; do [ -e \"$top/work/target/started\" ] && break; sleep 0.05; done\n";

fn pair(bad: &str) -> Project {
	let project = Project::new(PAIR);
	project.tool("bad", bad);
	project.tool("slow", STUBBORN);
	project.write("a.txt", "odd\n");
	project
}

fn slow_is_gone(project: &Project) -> bool {
	!is_alive(&fs::read_to_string(project.path("slow.pid")).unwrap())
}

#[test]
fn stubborn_check_is_cut_after_the_first_failure_and_run_by_the_next_call() {
	let project = pair(FINDING);
	let argument_list = ["run", "full", "--jobs", "2", "--wait", "600"];
	let shown = project.shown(&argument_list);

	assert!(shown.contains("KO 0|1/1 WAIT 1 "), "{shown}");
	assert!(
		shown.contains("not run after the first KO: slow"),
		"{shown}"
	);
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	assert!(slow_is_gone(&project));

	let next = project.shown(&["run", "full", "--jobs", "2", "fail-fast"]);
	assert!(next.contains("WAIT 1"), "0 cuts for every failure: {next}");
	assert_eq!(project.line_count("slow.log"), 1, "{next}");
	fs::write(project.path("quick"), "").unwrap();
	let last = project.shown(&argument_list);
	assert!(!last.contains("WAIT"), "{last}");
	assert_eq!(project.line_count("bad.log"), 1, "{last}");
	assert_eq!(project.line_count("slow.log"), 2, "{last}");
}

#[test]
fn suite_ended_by_the_cut_has_not_failed_and_keeps_nothing() {
	let project = cargo_project(SUITE);
	project.write("tests/sample.rs", ENDLESS_TEST);
	project.write("a.txt", "odd\n");
	project.tool("bad", &format!("{WAIT_FOR_TEST}{FINDING}"));
	let shown = project.shown(&["run", "full", "--jobs", "2", "--wait", "600"]);

	assert!(shown.contains("KO 0|1/1 WAIT 1 "), "{shown}");
	assert!(!shown.contains("KO test"), "{shown}");
	assert!(
		shown.contains("not run after the first KO: test\n"),
		"{shown}"
	);
}

#[test]
fn run_ends_within_its_time_and_says_how_to_go_on() {
	let project = pair("exit 0");
	let shown = project.shown(&["run", "full", "--jobs", "2", "--within", "3000"]);

	assert!(shown.contains("WAIT 1 "), "{shown}");
	assert!(shown.contains("not run within 3s: slow"), "{shown}");
	assert!(
		shown.contains("check --full --within TIME goes on from here"),
		"{shown}"
	);
	assert!(shown.ends_with("exit Some(75)\n"), "{shown}");
	assert!(slow_is_gone(&project));

	let alone = project.shown(&["run", "full", "--within", "3000"]);
	assert!(
		alone.contains("slow needs more than TIME in 1 piece: check --full slow"),
		"{alone}"
	);
}

#[test]
fn check_that_got_further_alone_goes_on_with_the_rest() {
	let project = Project::new(EACH);
	project.tool("each", EACH_TOOL);
	project.write("a.txt", "quick\n");
	project.write("b.txt", "slow\n");
	let argument_list = ["run", "full", "--jobs", "1", "--within", "4000"];

	let shown = project.shown(&argument_list);
	assert!(shown.contains("each (1 of 2 judged)\n"), "{shown}");
	assert!(shown.contains("TIME goes on from here"), "{shown}");
	fs::write(project.path("quick"), "").unwrap();
	assert_eq!(project.code(&argument_list), 0_i32);
	let log = fs::read_to_string(project.path("each.log")).unwrap();
	assert_eq!(log, "a.txt\nb.txt\nb.txt\n");
}

#[test]
fn check_after_one_that_did_not_run_does_not_run_either() {
	let project = Project::new(CHAIN);
	project.tool("bad", FINDING);
	project.tool("next", "echo run >>\"$top/next.log\"");
	project.write("a.txt", "odd\n");

	let shown = project.shown(&["run", "full"]);
	assert!(
		shown.contains("second (after bad), third (after second)"),
		"{shown}"
	);
	assert!(!project.path("next.log").exists(), "{shown}");
}

#[test]
fn failure_that_comes_back_is_new_again() {
	let project = pair(&format!("grep -q odd a.txt || exit 0\n{FINDING}"));
	fs::write(project.path("quick"), "").unwrap();
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	project.write("a.txt", "even\n");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	project.write("a.txt", "odd\n");
	project.write("b.md", "other\n");
	fs::remove_file(project.path("quick")).unwrap();

	let shown = project.shown(&[
		"run", "full", "--jobs", "2", "--wait", "300", "--within", "9000",
	]);
	assert!(shown.contains("not run after the first KO"), "{shown}");
}

#[test]
fn missing_program_ends_with_69_and_a_red_file_beside_it_with_1() {
	let setting = PAIR.replace("\"slow\"", "\"absent\"");
	let project = Project::new(&setting);
	project.tool("bad", "exit 0");
	project.write("a.txt", "odd\n");
	assert_eq!(project.code(&["run", "full"]), 69_i32);
	project.tool("bad", "exit 1");
	let shown = project.shown(&["run", "full", "force"]);
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
}

#[test]
fn failure_told_before_starts_no_clock() {
	let project = pair(FINDING);
	assert_eq!(project.code(&["run", "full", "--name", "bad"]), 1_i32);

	let patient = Started::new(
		&project,
		"patient",
		&["run", "full", "--jobs", "2", "--wait", "1"],
	);
	wait_until(&|| project.path("slow.pid").is_file());
	drop(project.run("sleep", &["0.3"]));
	assert!(!slow_is_gone(&project), "the known failure cut the run");
	patient.signal(&project, "-TERM");
	assert_eq!(patient.end().code, Some(143_i32));
	assert!(slow_is_gone(&project));
}

#[test]
fn failure_told_by_a_hook_is_new_by_hand() {
	let project = pair(FINDING);
	project.git(&["add", "a.txt"]);
	fs::write(project.path("quick"), "").unwrap();
	assert_eq!(project.code(&["hook", "pre-commit"]), 1_i32);
	fs::remove_file(project.path("quick")).unwrap();
	fs::write(project.path("slow.log"), "").unwrap();

	let shown = project.shown(&["run", "full", "--jobs", "2", "--wait", "300"]);
	assert!(shown.contains("WAIT 1"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
}

#[test]
fn report_is_written_after_each_check() {
	let project = pair(FINDING);
	let run = Started::new(&project, "run", &["run", "full", "--jobs", "2"]);
	wait_until(&|| project.path("slow.pid").is_file());
	let report = || {
		let folder = fs::read_dir(project.log_folder()).ok()?;
		folder
			.flatten()
			.find_map(|entry| fs::read_to_string(entry.path().join("report.json")).ok())
	};
	wait_until(&|| report().is_some_and(|text| text.contains("\"failed\"")));
	let text = report().unwrap();
	assert!(text.contains("\"passed\":false"), "{text}");
	assert!(text.contains("the run has not ended"), "{text}");
	assert!(text.contains("\"planned\""), "{text}");
	run.signal(&project, "-INT");
	assert_eq!(run.end().code, Some(130_i32));
	assert!(report().unwrap().contains("\"waiting\""));
}
