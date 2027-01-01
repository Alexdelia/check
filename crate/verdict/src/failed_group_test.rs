use std::collections::BTreeSet;

use crate::test_support::{NOW, Scratch, failure, key};
use crate::{FailedGroup, Failure};

#[test]
fn failure_holds_while_every_unit_that_failed_with_it_is_current() {
	let scratch = Scratch::new();
	let memory = scratch.memory();
	let grouped = Failure {
		group: Some(memory.keep_group(&[key("a"), key("b")]).unwrap()),
		..failure("odd")
	};
	let is_current = |known: &Failure, name_list: &[&str]| {
		let unit_set: BTreeSet<_> = name_list.iter().map(|name| key(name)).collect();
		let mut group = FailedGroup::new(&memory, unit_set, NOW);
		(
			group.is_current(known).unwrap(),
			group.is_current(known).unwrap(),
		)
	};

	assert_eq!(is_current(&grouped, &["a", "b", "c"]), (true, true));
	assert_eq!(is_current(&grouped, &["a", "c"]), (false, false));
	assert_eq!(is_current(&failure("odd"), &["c"]), (true, true));
	let lost = Failure {
		group: Some(key("lost")),
		..failure("odd")
	};
	assert_eq!(is_current(&lost, &["a", "b"]), (false, false));
}
