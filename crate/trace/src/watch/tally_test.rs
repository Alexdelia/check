use crate::watch::halt::Halt;
use crate::watch::tally::Tally;

fn is_whole(id_list: &[u64], end: u64) -> bool {
	let mut tally = Tally::default();
	for id in id_list {
		tally.count(*id);
		if *id == end {
			tally.end_at(*id);
		}
	}
	tally.is_whole()
}

#[test]
fn every_number_up_to_the_end_must_come() {
	assert!(is_whole(&[7, 8, 9], 9));
	assert!(is_whole(&[u64::MAX, 0, 1], 1));
	assert!(!is_whole(&[7, 9], 9));
	assert!(!is_whole(&[7, 8], 9));
	assert!(!is_whole(&[7, 9_000_000_000, 9_000_000_001], 9_000_000_001));
}

#[test]
fn order_does_not_matter_and_nothing_after_the_end_does() {
	assert!(is_whole(&[7, 9, 8, 10], 10));
	assert!(is_whole(&[7, 9, 10, 8], 10));
	assert!(is_whole(&[7, 8, 12], 8));
}

#[test]
fn call_whose_answer_found_nobody_is_missing() {
	let mut tally = Tally::default();
	tally.count(3);
	tally.lose(3);
	tally.count(4);
	tally.end_at(4);
	assert!(!tally.is_whole());
}

#[test]
fn call_lost_after_the_halt_does_not_matter_until_it() {
	for (before, after, expected) in [(vec![3, 4], vec![6], true), (vec![3, 5], vec![6], false)] {
		let halt = Halt::default();
		let mut tally = Tally::new(halt.clone());
		for id in before {
			tally.count(id);
		}
		halt.tell();
		for id in after {
			tally.count(id);
		}
		assert!(!tally.is_whole());
		assert_eq!(tally.is_whole_until_the_halt(), expected);
	}
}
