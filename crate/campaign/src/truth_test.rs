use crate::plain_verdict::PlainVerdict;
use crate::test_support::{failed_end, passed_end};
use crate::truth::PlainEnd;

fn crowded(failed: &[&str], unread_count: u64) -> PlainEnd {
	PlainEnd {
		unread_count,
		verdict: PlainVerdict::Broken("No space left on device".to_owned()),
		..failed_end(failed)
	}
}

#[test]
fn the_same_failing_tests_twice_are_red_whatever_the_text_says() {
	for (failed, unread_count) in [(["a"].as_slice(), 0), (&["a"], 1), (&[], 2)] {
		let twice = crowded(failed, unread_count).beside(&crowded(failed, unread_count));
		assert_eq!(twice.verdict, PlainVerdict::Failed);
	}
	for (first, second) in [
		(crowded(&[], 0), crowded(&[], 0)),
		(crowded(&["a"], 0), crowded(&["b"], 0)),
		(crowded(&["a"], 1), crowded(&["a"], 2)),
		(crowded(&["a"], 0), passed_end()),
		(crowded(&["a"], 0), failed_end(&["a"])),
	] {
		assert_eq!(second.clone().beside(&first), second);
	}
}
