use std::time::Duration;

use jiff::Timestamp;

use crate::leader_start::LeaderStart;

const fn second(count: u64) -> Duration {
	Duration::from_secs(count)
}

#[test]
fn only_a_shorter_limit_than_the_one_of_the_leader_ends_the_wait() {
	let start = LeaderStart {
		limit: second(10),
		started: Timestamp::UNIX_EPOCH,
	};
	let at = |count: i64| Timestamp::from_second(count).unwrap();

	assert!(!start.is_over(second(3), at(2)));
	assert!(start.is_over(second(3), at(3)));
	assert!(!start.is_over(second(10), at(60)));
	assert!(!start.is_over(second(20), at(60)));
	assert!(!start.is_over(second(3), at(-60)));
}
