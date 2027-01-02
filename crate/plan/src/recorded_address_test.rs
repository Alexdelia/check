use std::collections::BTreeSet;
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::net::{SocketAddr, UnixListener};
use std::process;

use trace::{Access, Refused};

use crate::RecordEnd;
use crate::recorded_test::{LATER, bench, keep, trace_of};

#[test]
fn address_that_refused_is_asked_again() {
	let bench = bench();
	let name = format!("check-plan-{number}", number = process::id());
	let mut trace = trace_of(&bench, &[("a.txt", Access::Read)]);
	trace.refused_set = BTreeSet::from([Refused::Socket(format!("@{name}").into())]);
	assert_eq!(keep(&bench, &trace, LATER), RecordEnd::Kept);
	assert_eq!(bench.outcome(), ["a passed 1"]);
	let address = SocketAddr::from_abstract_name(&name).unwrap();
	let listener = UnixListener::bind_addr(&address).unwrap();
	assert!(bench.outcome()[0].starts_with("a run project"));
	drop(listener);
	assert_eq!(bench.outcome(), ["a passed 1"]);
}
