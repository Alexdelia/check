use std::io::Write as _;
use std::net::TcpListener;
use std::thread::spawn;

use rustix::net::{
	AddressFamily, Ipv4Addr, SocketAddrV4, SocketFlags, SocketType, bind, listen, socket_with,
};

use crate::gate::FULL;
use crate::project::Project;

const GREEN: &str = "OK 1|0/1 TIME\nexit Some(0)\n";
const PLAN: [&str; 3] = ["run", "plan", "full"];
const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\n";

fn project(setting: &str, body: &str) -> Project {
	let project = Project::new(setting);
	project.tool("tool", &format!("echo run >>\"$top/tool.log\"\n{body}"));
	for name in ["a.json", "b", "log/last", "other"] {
		project.write(name, "1\n");
	}
	project.commit("files");
	project
}

fn run_count(project: &Project) -> usize {
	drop(project.shown(&FULL));
	project.line_count("tool.log")
}

fn served_port() -> u16 {
	let socket = socket_with(
		AddressFamily::INET,
		SocketType::STREAM,
		SocketFlags::CLOEXEC,
		None,
	)
	.unwrap();
	bind(&socket, &SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
	listen(&socket, 8).unwrap();
	let listener = TcpListener::from(socket);
	let port = listener.local_addr().unwrap().port();
	drop(spawn(move || {
		for stream in listener.incoming() {
			stream.unwrap().write_all(b"yes\n").unwrap();
		}
	}));
	port
}

fn asking(setting: &str) -> Project {
	let port = served_port();
	let ask = format!("read -r _ <a.json\nexec 3<>/dev/tcp/127.0.0.1/{port}\nread -r _ <&3");
	project(setting, &ask)
}

#[test]
fn command_is_recorded_and_its_input_only_adds() {
	let project = project(
		&format!("{SETTING}input = [\"b\", \"!log/\"]\n"),
		"read -r _ <a.json; read -r _ <log/last",
	);
	assert_eq!(run_count(&project), 1);
	project.write("other", "2\n");
	project.write("log/last", "2\n");
	assert_eq!(run_count(&project), 1);
	project.write("a.json", "2\n");
	assert_eq!(run_count(&project), 2);
	project.write("b", "2\n");
	assert_eq!(run_count(&project), 3);
}

#[test]
fn file_the_command_names_and_input_takes_away_counts_only_without_a_trace() {
	for (more, body, wanted) in [
		("input = [\"!b\"]\n", "read -r _ <b", 1),
		("file = [\"a.json\"]\ninput = [\"!b\"]\n", "", 2),
	] {
		let setting = format!("[check.a]\ncommand = [\"tool\", \"b\"]\n{more}");
		let project = project(&setting, body);
		assert_eq!(run_count(&project), 1, "{more}");
		project.write("b", "2\n");
		assert_eq!(run_count(&project), wanted, "{more}");
	}
}

#[test]
fn reason_names_what_changed_since_the_newest_run() {
	let project = project(SETTING, "read -r _ <a.json; read -r _ <b");
	for name in ["a.json", "b"] {
		drop(project.shown(&FULL));
		project.write(name, "2\n");
	}
	let planned = project.shown(&PLAN);
	assert!(planned.contains("b changed\n"), "{planned}");
}

#[test]
fn result_of_a_service_is_stored_only_with_a_promise() {
	let plain = asking(SETTING);
	let shown = plain.shown(&FULL);
	assert!(
		shown.contains("warning: a: it used the network, 127.0.0.1:"),
		"{shown}"
	);
	let planned = plain.shown(&PLAN);
	assert!(
		planned.contains("it used the network, 127.0.0.1:"),
		"{planned}"
	);
	assert_eq!(run_count(&plain), 2);

	let promised = asking(&format!("{SETTING}cache = true\ninput = [\"b\"]\n"));
	assert_eq!(promised.shown(&FULL), GREEN);
	promised.write("other", "2\n");
	assert_eq!(run_count(&promised), 1);
	promised.write("a.json", "2\n");
	assert_eq!(run_count(&promised), 2);
}

#[test]
fn untraced_command_is_stored_only_with_a_promise() {
	let mut plain = project(&format!("{SETTING}[check.final-newline]\n"), "");
	plain.trace_each_run();
	for turn in 1..=2 {
		let shown = plain.shown(&FULL);
		assert!(
			shown.starts_with("warning: 1 check runs every time: cannot trace what it reads, "),
			"{shown}"
		);
		assert_eq!(plain.line_count("tool.log"), turn);
	}
	let shown = plain.shown(&FULL);
	assert!(shown.contains("OK 1|0/1 CACHE 1"), "{shown}");

	for (more, edited) in [("", "other"), ("input = [\"b\"]\n", "b")] {
		let mut promised = project(&format!("{SETTING}cache = true\n{more}"), "");
		promised.trace_each_run();
		assert_eq!(promised.shown(&FULL), GREEN, "{more}");
		assert_eq!(run_count(&promised), 1, "{more}");
		promised.write(edited, "2\n");
		assert_eq!(run_count(&promised), 2, "{more}");
	}
}

#[test]
fn command_that_chooses_by_its_last_run_is_never_stored() {
	for setting in [
		"command = [\"pytest\", \"--lf\"]\ncache = true\n",
		"command = [\"pytest\"]\nenv = { PYTEST_ADDOPTS = \"--lf\" }\n",
		"command = [\"pytest\", \"a\"]\nvariant = [[\"--lf\"]]\n",
		"command = [\"pytest\"]\nmarker = \"pytest.ini\"\n",
		"command = [\"script\"]\ncache = true\n",
	] {
		let project = Project::new(&format!("[check.a]\n{setting}"));
		project.tool("script", "cd one; exec pytest");
		project.tool(
			"pytest",
			"echo run >>\"$top/tool.log\"; if [ -e pytest.ini ]; then read -r _ <pytest.ini; fi",
		);
		project.write("one/pytest.ini", "[pytest]\naddopts = --lf\n");
		for turn in 1..=2 {
			assert_eq!(
				project.shown(&FULL),
				format!(
					"warning: a: --lf chooses by the last run: result not stored\nhelp: without --lf the result is stored\n{GREEN}"
				),
				"{setting}"
			);
			assert_eq!(project.line_count("tool.log"), turn, "{setting}");
		}
	}
}

#[test]
fn choice_made_inside_a_script_is_never_stored() {
	for script in [
		"pytest --lf",
		"PYTEST_ADDOPTS=--lf pytest",
		"python3 run.py --lf",
	] {
		let project = project(SETTING, script);
		project.tool("pytest", "");
		project.tool("python3", "read -r _ <_pytest/main.py");
		project.write("_pytest/main.py", "1\n");
		for turn in 1..=2 {
			assert_eq!(
				project.shown(&FULL),
				format!(
					"warning: a: --lf chooses by the last run: result not stored\nhelp: without --lf the result is stored\n{GREEN}"
				),
				"{script}"
			);
			assert_eq!(project.line_count("tool.log"), turn, "{script}");
		}
	}
}
