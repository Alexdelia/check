use rustix::net::{
	AddressFamily, Ipv4Addr, SocketAddrV4, SocketFlags, SocketType, bind, getsockname, listen,
	socket_with,
};
use trace::{Refused, Trace, Unseen};

use crate::project::Project;

const NOBODY: &str = "(: </dev/tcp/127.0.0.1/1) 2>/dev/null || :";

fn trace_of(script: &str) -> Trace {
	Project::with_supervisor().trace(&["-c", script])
}

#[test]
fn port_where_nobody_listens_is_told_apart_from_the_network() {
	let trace = trace_of(NOBODY);
	assert_eq!(trace.unseen_list, []);
	let refused = Refused::Port("127.0.0.1:1".to_owned());
	assert_eq!(trace.refused_set.into_iter().collect::<Vec<_>>(), [refused]);
}

#[test]
fn port_where_somebody_listens_is_the_network() {
	let socket = socket_with(
		AddressFamily::INET,
		SocketType::STREAM,
		SocketFlags::CLOEXEC,
		None,
	)
	.unwrap();
	bind(&socket, &SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).unwrap();
	listen(&socket, 1).unwrap();
	let address = SocketAddrV4::try_from(getsockname(&socket).unwrap()).unwrap();
	let port = address.port();
	let trace = trace_of(&format!(": </dev/tcp/127.0.0.1/{port}"));
	assert_eq!(trace.unseen_list, [Unseen::Network(address.to_string())]);
	assert!(trace.refused_set.is_empty());
}
