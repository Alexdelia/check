use std::path::PathBuf;

use crate::test_support::Sandbox;
use crate::{Role, Trace, changed_input};

fn changed(sandbox: &Sandbox, name: &str) -> bool {
	let trace = Trace {
		modified_set: [sandbox.path(name)].into(),
		..Trace::default()
	};
	sandbox
		.with_place(|place| changed_input(&trace, place))
		.is_some()
}

#[test]
fn input_the_run_changed_is_named_unless_it_is_state_of_a_tool() {
	let mut sandbox = Sandbox::new().ignore("target");
	sandbox.set_role("cache", Role::OwnWriteNever(PathBuf::from("cache")));
	assert!(changed(&sandbox, "a"));
	assert!(!changed(&sandbox, "cache"));
	assert!(!changed(&sandbox, "target/a"));
}
