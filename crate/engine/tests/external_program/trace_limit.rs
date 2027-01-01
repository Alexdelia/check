use rustix::net::{
	AddressFamily, Ipv4Addr, SocketAddrV4, SocketFlags, SocketType, bind, getsockname, listen,
	socket_with,
};

use crate::gate::{FORCE, FULL};
use crate::project::Project;
use crate::when_watched::when_watched;

const CHAIN: &str = r#"
echo 'if ((EPOCHSECONDS > $1)); then echo late >"$2"; exit; fi; sleep 0.01; setsid bash "$0" "$@" &' >"$top/next"
setsid bash "$top/next" $((EPOCHSECONDS + 12)) "$top/late" </dev/null >/dev/null 2>&1 &
"#;
const RECORDED: &str = "[check.a]\ncommand = [\"tool\"]\ninput = \"recorded\"\n";
const SHORT: [&str; 4] = ["run", "full", "--timeout", "1500"];
const TRACES: &str = "strace --seccomp-bpf --follow-forks -e trace=openat -o /dev/null true";

fn project(body: &str) -> Project {
	project_of(Project::new(RECORDED), body)
}

fn project_of(project: Project, body: &str) -> Project {
	project.tool("tool", &format!("echo run >>\"$top/tool.log\"\n{body}"));
	project.write("word.txt", "one\n");
	project.commit("files");
	project
}

#[test]
fn check_that_only_the_tracer_makes_too_slow_passes() {
	let project = project(&format!(
		"if {watched}; then while ((SECONDS < 30)); do [ -e word.txt ]; done; exit 1; fi",
		watched = when_watched()
	));
	assert_eq!(
		project.shown(&SHORT),
		"warning: a: it reached its time limit while it was traced: result not stored\nOK 1|0/1 TIME\nexit Some(0)\n"
	);
	assert_eq!(project.line_count("tool.log"), 2);
}

#[test]
fn check_that_hangs_is_not_asked_again() {
	let project = project("sleep 9");
	assert_eq!(project.code(&SHORT), 1_i32);
	assert_eq!(project.line_count("tool.log"), 1);
}

#[test]
fn short_failure_does_not_blame_the_trace() {
	let project = project("for turn in {1..200}; do [ -e word.txt ]; done; echo wrong; exit 1");
	let shown = project.shown(&FULL);
	assert!(shown.contains("error: wrong\n"), "{shown}");
	assert!(!shown.contains("traced"), "{shown}");
}

#[test]
fn check_is_traced_again_when_the_cause_is_gone() {
	let project = project(&format!(
		"read -r word <word.txt\nif [ \"$word\" = one ]; then {TRACES}; fi"
	));
	assert_eq!(project.code(&FULL), 0_i32);
	project.write("word.txt", "two\n");
	let shown = project.shown(&FULL);
	assert_eq!(
		shown,
		"warning: a: it traces another program, as seen in an earlier run: result not stored\nhelp: check --force a traces it again\nOK 1|0/1 TIME\nexit Some(0)\n"
	);
	assert_eq!(project.shown(&FULL), "OK 1|0/1 TIME\nexit Some(0)\n");
	let run_count = project.line_count("tool.log");
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("tool.log"), run_count);
}

#[test]
fn pass_that_found_nobody_at_a_port_does_not_hide_the_server_that_comes_later() {
	let socket = socket_with(
		AddressFamily::INET,
		SocketType::STREAM,
		SocketFlags::CLOEXEC,
		None,
	)
	.unwrap();
	bind(&socket, &SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
	let port = SocketAddrV4::try_from(getsockname(&socket).unwrap())
		.unwrap()
		.port();
	let project = project(&format!("! (: </dev/tcp/127.0.0.1/{port}) 2>/dev/null"));
	let shown = project.shown(&FULL);
	assert_eq!(
		shown,
		format!(
			"warning: a: nobody answered it at 127.0.0.1:{port}: result not stored\nOK 1|0/1 TIME\nexit Some(0)\n"
		)
	);
	listen(&socket, 1).unwrap();
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn file_in_shared_memory_is_an_input() {
	let bare = Project::new_in("/dev/shm", RECORDED);
	let project = project_of(bare, "read -r word <word.txt; [ \"$word\" = one ]");
	assert_eq!(project.code(&FULL), 0_i32);
	project.write("word.txt", "bad\n");
	assert_eq!(project.code(&FULL), 1_i32);
}

#[test]
fn chain_of_daemons_does_not_hold_the_run() {
	let project = project(CHAIN);
	for _ in 0_i32..3_i32 {
		let shown = project.shown(&FORCE);
		assert!(shown.contains("left running: "), "{shown}");
		assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
		assert!(!project.path("late").exists(), "{shown}");
	}
}

#[test]
fn input_written_again_unchanged_is_no_failure_where_no_trace_is_possible() {
	let mut bare = Project::new("[check.a]\ncommand = [\"tool\"]\ninput = [\"word.txt\"]\n");
	bare.trace_each_run();
	let project = project_of(bare, "word=$(<word.txt); echo \"$word\" >word.txt");
	for _ in 0_i32..2_i32 {
		let shown = project.shown(&FULL);
		assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
	}
}
