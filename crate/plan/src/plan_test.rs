use std::collections::BTreeMap;
use std::io;
use std::time::Duration;

use capture::{Call, Capture, Captured};
use environment::Caller;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::{outcome_list, ready};
use crate::{Plan, PlanRequest, plan};

struct NoProcess;

impl Capture for NoProcess {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		Err(io::Error::other(format!("{argv:?}", argv = call.argv())))
	}
}

fn planned(bench: &mut Bench, caller: &Caller) -> Plan {
	bench.now = bench.now.checked_add(Duration::from_secs(1)).unwrap();
	let request = PlanRequest {
		caller,
		capture: &NoProcess,
		now: bench.now,
		option: &bench.option,
		store: &bench.store,
		workspace: &bench.workspace(),
	};
	assert!(format!("{request:?}").starts_with("PlanRequest"));
	plan(&request).unwrap()
}

fn caller(bench: &Bench) -> Caller {
	Caller {
		directory: bench.disk.root.clone(),
		variable_map: BTreeMap::from([
			("PATH".into(), bench.disk.path("../bin").into()),
			("TERM".into(), "first".into()),
		]),
		..Caller::default()
	}
}

#[test]
fn environment_of_the_caller_is_used() {
	let mut bench = Bench::new(
		"[check.a]\ncommand = [\"tool\"]\ninput = [\"*.txt\"]\npass_env = [\"SEEN\"]\n",
		&[("a.txt", "")],
	);
	let mut caller = caller(&bench);
	assert_eq!(
		outcome_list(&planned(&mut bench, &caller)),
		["a blocked MissingProgram([\"tool\"])"]
	);
	bench.disk.write("../bin/tool", "1");
	bench.disk.mode("../bin/tool", 0o755);
	let first = planned(&mut bench, &caller);
	assert_eq!(outcome_list(&first), ["a run project: new"]);

	drop(caller.variable_map.insert("TERM".into(), "other".into()));
	assert_eq!(
		ready(&planned(&mut bench, &caller), "a").identity,
		ready(&first, "a").identity
	);
	drop(caller.variable_map.insert("SEEN".into(), "1".into()));
	assert_ne!(
		ready(&planned(&mut bench, &caller), "a").identity,
		ready(&first, "a").identity
	);
}

#[test]
fn file_named_by_a_passed_variable_counts() {
	let mut bench = Bench::new(
		"[check.a]\ncommand = [\"tool\"]\nfile = [\"*.txt\"]\ninput = []\npass_env = [\"SEEN_*\"]\n",
		&[("a.txt", ""), ("dx/x.cfg", "1")],
	);
	bench.disk.write("../bin/tool", "1");
	bench.disk.mode("../bin/tool", 0o755);
	let mut caller = caller(&bench);
	drop(
		caller
			.variable_map
			.insert("SEEN_AT".into(), bench.disk.path("dx/x.cfg").into()),
	);
	let first = planned(&mut bench, &caller);
	assert!(
		ready(&first, "a")
			.record
			.part_map
			.contains_key("file dx/x.cfg")
	);
	bench.disk.write("dx/x.cfg", "2");
	assert_ne!(
		ready(&planned(&mut bench, &caller), "a").identity,
		ready(&first, "a").identity
	);
}
