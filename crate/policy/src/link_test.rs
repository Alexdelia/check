use std::path::PathBuf;

use crate::FileState;
use crate::Policy::Link;
use crate::test_support::{assert_accepted, stated_report};

#[test]
fn a_link_without_a_target_and_a_lost_link_are_told() {
	assert_accepted(&Link, "a", &["../b"]);
	assert_eq!(
		stated_report(
			&Link,
			"a",
			"",
			&FileState {
				lost_target: Some(PathBuf::from("../b")),
				..FileState::default()
			}
		),
		["link to `../b`, which is not there"]
	);
	assert_eq!(
		stated_report(
			&Link,
			"a",
			"",
			&FileState {
				was_link: true,
				..FileState::default()
			}
		),
		["was a link, now it is a file that holds the path of its target"]
	);
}
