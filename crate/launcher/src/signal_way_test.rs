use crate::signal_way::{
	HANDLED_LIST, NEVER_ASKED_LIST, can_be_handled, comes_by_itself, is_handler_told,
};

const HIGHEST: u32 = 64;

#[test]
fn sender_is_told_of_each_signal_that_does_not_come_by_itself() {
	for signal in 0..=HIGHEST {
		assert_eq!(
			NEVER_ASKED_LIST.contains(&signal),
			comes_by_itself(signal.into()) || [0, 9].contains(&signal),
			"{signal}"
		);
	}
}

#[test]
fn handler_is_told_of_each_signal_that_comes_by_itself() {
	for signal in 0..=HIGHEST {
		let is_told = is_handler_told(signal.into());
		assert_eq!(HANDLED_LIST.contains(&signal), is_told, "{signal}");
		assert!(is_told || !comes_by_itself(signal.into()), "{signal}");
	}
}

#[test]
fn handler_is_possible_for_all_but_2_signals() {
	let list: Vec<u64> = (0..=65).filter(|signal| !can_be_handled(*signal)).collect();
	assert_eq!(list, [0, 9, 19, 65]);
}
