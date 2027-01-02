use std::fmt::Write as _;
use std::fs;

use insta::assert_snapshot;

use crate::project::Project;
use crate::started::{Started, is_alive, wait_until};

const SETTING: &str =
	"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n";
const TOOL: &str = "
echo run >>\"$top/gated.log\"
echo $$ >\"$top/started\"
read -r answer <\"$top/gate\"
exit \"$answer\"
";

fn gated_project() -> Project {
	let project = Project::new(SETTING);
	project.tool("gated", TOOL);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	project
}

fn open(project: &Project, answer: &str) {
	fs::write(project.path("gate"), format!("{answer}\n")).unwrap();
}

fn tool_pid(project: &Project) -> String {
	fs::read_to_string(project.path("started")).unwrap()
}

fn wait_for_flight(project: &Project, follower: &Started) {
	wait_until(&|| follower.is_waiting(project));
}

#[test]
fn second_run_follows_the_first_one_and_the_tool_runs_once() {
	for (answer, code) in [("0", 0_i32), ("1", 1_i32)] {
		let project = gated_project();
		let leader = Started::new(&project, "leader", &["run", "full"]);
		drop(tool_pid(&project));
		let follower = Started::new(&project, "follower", &["run", "full", "force"]);
		wait_for_flight(&project, &follower);
		open(&project, answer);

		assert_eq!(leader.end().code, Some(code));
		assert_eq!(follower.end().code, Some(code));
		assert_eq!(project.line_count("gated.log"), 1, "{answer}");
	}
}

#[test]
fn follower_runs_the_tool_when_the_leader_is_killed() {
	let project = gated_project();
	let leader = Started::new(&project, "leader", &["run", "full"]);
	let orphan = tool_pid(&project);
	let follower = Started::new(&project, "follower", &["run", "full"]);
	wait_for_flight(&project, &follower);
	leader.signal(&project, "-KILL");
	assert_eq!(leader.end().code, None);
	let second = tool_pid(&project);
	if is_alive(&orphan) {
		drop(project.run("kill", &["-KILL", orphan.trim()]));
	}
	open(&project, "0");

	assert_ne!(orphan, second);
	assert_eq!(follower.end().code, Some(0_i32));
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn follower_gives_up_at_its_timeout_and_names_the_run_it_waited_for() {
	let project = gated_project();
	let leader = Started::new(&project, "leader", &["run", "full"]);
	drop(tool_pid(&project));
	let shown = project
		.shown(&["run", "full", "--timeout", "300"])
		.replace(leader.pid(), "PID");
	open(&project, "0");

	assert_eq!(leader.end().code, Some(0_i32));
	assert_snapshot!("waited_too_long", shown);
}

#[test]
fn time_out_of_the_leader_is_no_answer_for_a_run_that_may_wait_longer() {
	let project = gated_project();
	let leader = Started::new(&project, "leader", &["run", "full", "--timeout", "500"]);
	drop(tool_pid(&project));
	let follower = Started::new(&project, "follower", &["run", "full", "--timeout", "4000"]);
	wait_for_flight(&project, &follower);
	assert_eq!(leader.end().code, Some(1_i32));
	drop(tool_pid(&project));
	open(&project, "0");

	assert_eq!(follower.end().code, Some(0_i32));
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn time_out_of_the_leader_answers_a_run_with_the_same_limit() {
	let project = gated_project();
	let argument_list = ["run", "full", "--timeout", "500"];
	let leader = Started::new(&project, "leader", &argument_list);
	drop(tool_pid(&project));
	let follower = Started::new(&project, "follower", &argument_list);
	wait_for_flight(&project, &follower);

	assert_eq!(leader.end().code, Some(1_i32));
	assert_eq!(follower.end().code, Some(1_i32));
	assert_eq!(project.line_count("gated.log"), 1);
}

#[test]
fn follower_waits_as_long_as_the_leader_waits_for_a_lane() {
	let setting = "[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\nlane = \"x\"\n\n[check.b]\ncommand = [\"quick\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\nlane = \"x\"\n";
	let project = Project::new(setting);
	project.tool("gated", TOOL);
	project.tool("quick", "echo run >>\"$top/quick.log\"");
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	let holder = Started::new(
		&project,
		"holder",
		&["run", "full", "--name", "a", "--timeout", "60000"],
	);
	drop(tool_pid(&project));
	let argument_list = ["run", "full", "--name", "b", "--timeout", "400"];
	let leader = Started::new(&project, "leader", &argument_list);
	wait_until(&|| leader.has_flight(&project));
	let follower = Started::new(&project, "follower", &argument_list);
	wait_for_flight(&project, &follower);
	drop(project.run("sleep", &["0.8"]));
	open(&project, "0");

	assert_eq!(holder.end().code, Some(0_i32));
	assert_eq!(leader.end().code, Some(0_i32));
	assert_eq!(follower.end().code, Some(0_i32));
	assert_eq!(project.line_count("quick.log"), 1);
}

#[test]
fn interrupted_run_leaves_nothing_behind_and_stores_nothing() {
	let project = gated_project();
	let run = Started::new(&project, "run", &["run", "full"]);
	let tool = tool_pid(&project);
	run.signal(&project, "-INT");
	let captured = run.end();

	assert!(!is_alive(&tool));
	assert_eq!(captured.code, Some(130_i32));
	assert_snapshot!("interrupted", project.masked(&captured));
	assert_eq!(
		project.shown(&["run", "plan", "full"]),
		"a new\nexit Some(0)\n"
	);
}

#[test]
fn interrupted_json_run_still_writes_its_document() {
	let project = gated_project();
	let run = Started::new(&project, "run", &["run", "full", "json"]);
	drop(tool_pid(&project));
	run.signal(&project, "-INT");
	let captured = run.end();
	let document: serde_json::Value = serde_json::from_slice(&captured.stdout).unwrap();

	assert_eq!(captured.code, Some(130_i32));
	assert_eq!(document["passed"], false);
	assert_eq!(document["error"]["message"], "interrupted");
}

#[test]
fn interrupted_follower_ends_at_once_and_the_leader_goes_on() {
	let project = gated_project();
	let leader = Started::new(&project, "leader", &["run", "full"]);
	drop(tool_pid(&project));
	let follower = Started::new(&project, "follower", &["run", "full"]);
	wait_for_flight(&project, &follower);
	follower.signal(&project, "-INT");

	assert_eq!(follower.end().code, Some(130_i32));
	open(&project, "0");
	assert_eq!(leader.end().code, Some(0_i32));
	assert_eq!(project.line_count("gated.log"), 1);
}

#[test]
fn fail_fast_stops_the_checks_that_run() {
	let project = Project::new(
		"[check.bad]\ncommand = [\"bad\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n\n[check.slow]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n",
	);
	project.tool("gated", TOOL);
	project.tool("bad", "cat \"$top/started\" >\"$top/slow.pid\"; exit 1");
	drop(project.fifo("started"));
	drop(project.fifo("gate"));

	assert_snapshot!(
		"fail_fast",
		project.shown(&["run", "full", "fail-fast", "--jobs", "2"])
	);
	let slow = fs::read_to_string(project.path("slow.pid")).unwrap();
	assert!(!is_alive(&slow));
}

#[test]
fn no_check_starts_after_the_first_failure() {
	let mut setting =
		"[check.bad]\ncommand = [\"bad\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n".to_owned();
	for number in 0_i32..20_i32 {
		write!(
			setting,
			"\n[check.c{number}]\ncommand = [\"counted\", \"{number}\"]\ninput = [\"**\"]\n"
		)
		.unwrap();
	}
	let project = Project::new(&setting);
	project.tool("bad", "echo bad >>\"$top/order.log\"; exit 1");
	project.tool("counted", "echo counted >>\"$top/order.log\"");

	let shown = project.shown(&["run", "full", "fail-fast", "--jobs", "1"]);
	let order = fs::read_to_string(project.path("order.log")).unwrap();

	assert!(shown.contains("KO bad"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	assert_eq!(order.lines().last(), Some("bad"), "{order}{shown}");
}

#[test]
fn stored_failure_lets_nothing_start_with_fail_fast() {
	let project = Project::new(
		"[check.bad]\ncommand = [\"bad\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\nparser = \"gcc\"\n\n[check.counted]\ncommand = [\"counted\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n",
	);
	project.write("a.txt", "odd\n");
	project.tool("bad", "echo \"a.txt:1:1: error: odd\"; exit 1");
	project.tool("counted", "echo run >>\"$top/counted.log\"");
	assert_eq!(project.code(&["run", "full", "--name", "bad"]), 1_i32);

	let shown = project.shown(&["run", "full", "fail-fast"]);

	assert!(shown.contains("stored result"), "{shown}");
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	assert_eq!(project.line_count("counted.log"), 0, "{shown}");
}
