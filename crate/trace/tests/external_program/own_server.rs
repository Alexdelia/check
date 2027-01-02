use std::os::fd::{AsRawFd as _, OwnedFd};
use std::os::unix::net::UnixListener;
use std::process;
use std::sync::Arc;

use rustix::net::{
	AddressFamily, Ipv4Addr, SocketAddrV4, SocketFlags, SocketType, bind, getsockname, listen,
	socket_with, sockopt,
};
use trace::{Cut, StartRule, Trace, Unseen};

use crate::project::Project;

const COMPILE: &str = "mkdir -p ignored && cc -pthread -o ignored/way ignored/way.c";
const NOT_SUPPORTED: i32 = 9;
const SOURCE: &str = include_str!("../fixture/loopback.c");

fn project() -> Project {
	let project = Project::with_supervisor();
	project.write("ignored/way.c", SOURCE);
	assert!(project.passes(COMPILE));
	project
}

fn trace_of(project: &Project, word_list: &[&str]) -> Option<Trace> {
	let captured = project.watched_program(&project.path("ignored/way"), word_list);
	if captured.code == Some(NOT_SUPPORTED) {
		return None;
	}
	assert!(captured.passed(), "{word_list:?}: {captured:?}");
	Some(project.read_trace().unwrap())
}

fn open_port(socket_flag: SocketFlags, is_shared: bool) -> (OwnedFd, SocketAddrV4) {
	let socket = socket_with(AddressFamily::INET, SocketType::STREAM, socket_flag, None).unwrap();
	sockopt::set_socket_reuseport(&socket, is_shared).unwrap();
	bind(&socket, &SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
	listen(&socket, 16).unwrap();
	let address = SocketAddrV4::try_from(getsockname(&socket).unwrap()).unwrap();
	(socket, address)
}

#[test]
fn server_of_the_run_itself_is_no_network() {
	let project = project();
	let name = format!("@check-trace-own-{number}", number = process::id());
	for word_list in [
		["thread", ""],
		["process", ""],
		["everywhere", ""],
		["asked anywhere", ""],
		["six", ""],
		["four to six", ""],
		["datagram", ""],
		["datagram six", ""],
		["abstract", &name],
	] {
		if let Some(trace) = trace_of(&project, &word_list) {
			assert_eq!(trace.unseen_list, [], "{word_list:?}");
			assert!(trace.refused_set.is_empty(), "{word_list:?}");
		}
	}
}

#[test]
fn own_server_behind_a_path_is_no_service() {
	for way in ["path", "link", "moved"] {
		let trace = trace_of(&project(), &[way]).unwrap();
		assert_eq!(trace.unseen_list, [], "{way}");
	}
}

#[test]
fn port_shared_with_a_stranger_is_the_network() {
	let (_stranger, address) = open_port(SocketFlags::CLOEXEC, true);
	let port = address.port().to_string();
	let trace = trace_of(&project(), &["beside", &port]).unwrap();
	assert_eq!(trace.unseen_list, [Unseen::Network(address.to_string())]);
}

#[test]
fn socket_that_was_handed_in_is_the_network() {
	let (socket, address) = open_port(SocketFlags::empty(), false);
	let number = socket.as_raw_fd().to_string();
	let trace = trace_of(&project(), &["handed in", &number]).unwrap();
	assert_eq!(trace.unseen_list, [Unseen::Network(address.to_string())]);
}

#[test]
fn socket_that_was_handed_in_before_it_had_a_port_is_the_network() {
	let socket = socket_with(
		AddressFamily::INET,
		SocketType::STREAM,
		SocketFlags::empty(),
		None,
	)
	.unwrap();
	let number = socket.as_raw_fd().to_string();
	let trace = trace_of(&project(), &["bound after handed in", &number]).unwrap();
	let address = SocketAddrV4::try_from(getsockname(&socket).unwrap()).unwrap();
	assert_eq!(trace.unseen_list, [Unseen::Network(address.to_string())]);
}

#[test]
fn port_of_another_network_is_never_known() {
	let (free, address) = open_port(SocketFlags::CLOEXEC, false);
	drop(free);
	let port = address.port().to_string();
	if let Some(trace) = trace_of(&project(), &["out of its network", &port]) {
		assert_eq!(trace.unseen_list, [Unseen::Network(address.to_string())]);
	}
}

#[test]
fn server_of_the_run_before_is_the_network() {
	let project = project();
	let (_server, address) = open_port(SocketFlags::CLOEXEC, false);
	let script = format!(": </dev/tcp/127.0.0.1/{port}", port = address.port());
	for _ in 0_i32..2_i32 {
		let trace = project.trace(&["-c", &script]);
		assert_eq!(trace.unseen_list, [Unseen::Network(address.to_string())]);
	}
}

#[test]
fn service_with_the_name_an_own_server_gets_later_is_told() {
	let project = project();
	let _path = UnixListener::bind(project.path("stranger")).unwrap();
	let mixed = "ignored/way knock stranger && rm stranger && ignored/way path stranger";
	let trace = project.trace(&["-c", mixed]);
	assert_eq!(
		trace.unseen_list,
		[Unseen::Daemon(project.path("stranger"))]
	);
}

#[test]
fn answer_of_every_connection_of_a_run_is_its_own() {
	let trace = trace_of(&project(), &["many", "500"]).unwrap();
	assert_eq!(trace.unseen_list, []);
}

#[test]
fn client_that_came_before_its_own_server_was_refused() {
	let trace = trace_of(&project(), &["waited"]).unwrap();
	assert_eq!(trace.unseen_list, []);
	assert_eq!(trace.refused_set.len(), 1);
}

fn told_in_parts(project: &Project, apart_list: &'static [&str]) -> Vec<Vec<Unseen>> {
	let way = project.path("ignored/way").display().to_string();
	let script =
		format!("{way} serve door & until [ -e ready ]; do :; done; {way} knock door; kill $!");
	let rule: StartRule = Arc::new(move |start| {
		let word = start.argument_list.get(1).and_then(|known| known.to_str());
		start.argument_list.len() == 3 && word.is_some_and(|known| apart_list.contains(&known))
	});
	let cut = Cut {
		document_folder: None,
		start_rule: Some(rule),
	};
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", &script],
	);
	assert!(captured.passed(), "{captured:?}");
	assert_eq!(project.watched_trace().unseen_list, []);
	report
		.part_list
		.iter()
		.map(|part| part.trace.unseen_list.clone())
		.filter(|unseen_list| !unseen_list.is_empty())
		.collect()
}

#[test]
fn server_in_another_part_of_the_run_is_told_to_the_part_that_asks_it() {
	let project = project();
	let told = vec![Unseen::Daemon(project.path("door"))];
	assert_eq!(told_in_parts(&project, &["serve", "knock"]), [told]);
}

#[test]
fn server_of_the_part_around_is_told_to_nobody() {
	let told_list = told_in_parts(&project(), &["knock"]);
	assert_eq!(told_list, Vec::<Vec<Unseen>>::new());
}
