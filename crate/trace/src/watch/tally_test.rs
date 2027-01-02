use crate::watch::tally::Tally;

fn is_whole(id_list: &[u64], end: u64) -> bool {
	let mut tally = Tally::default();
	for id in id_list {
		tally.count(*id);
		if *id == end {
			tally.end_at(*id);
		}
	}
	tally.has_an_end() && !tally.misses_a_call()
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
	assert!(tally.misses_a_call());
}
