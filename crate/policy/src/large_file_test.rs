use crate::Policy;
use crate::test_support::{assert_accepted, report};

#[test]
fn large_file_refuses_a_content_over_the_limit_even_binary() {
	let policy = Policy::LargeFile { limit: 3 };
	assert_accepted(&policy, "a.png", &["", "abc"]);
	assert_eq!(report(&policy, "a.png", b"ab\0c"), ["1: 4 bytes, limit 3"]);
}
