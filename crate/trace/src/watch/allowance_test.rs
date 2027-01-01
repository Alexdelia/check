use crate::watch::allowance::Allowance;

#[test]
fn what_was_held_is_given_back_when_it_is_dropped() {
	let allowance = Allowance::new(3);
	let pair = allowance.hold(2, "pair").unwrap();
	assert_eq!(*pair.held(), "pair");
	assert!(allowance.clone().hold(2, ()).is_none());
	let single = allowance.hold(1, ()).unwrap();
	assert!(allowance.hold(1, ()).is_none());
	drop(pair);
	assert!(allowance.hold(3, ()).is_none());
	drop(single);
	assert!(allowance.hold(3, ()).is_some());
}
