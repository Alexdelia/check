use std::path::PathBuf;

use finding::Finding;

use crate::finding_group::FindingGroup;

fn finding(line: u32, message: &str) -> Finding {
	Finding {
		column: Some(5),
		line: Some(line),
		message: message.to_owned(),
		path: Some(PathBuf::from("a.rs")),
		..Finding::default()
	}
}

fn told(finding_list: &[Finding]) -> Vec<(u32, Option<String>)> {
	FindingGroup::list(finding_list.iter().collect())
		.iter()
		.map(|group| (group.first().line.unwrap(), group.also_text()))
		.collect()
}

#[test]
fn same_text_in_1_file_is_told_once() {
	let other = Finding {
		path: Some(PathBuf::from("b.rs")),
		..finding(4, "odd")
	};
	assert_eq!(
		told(&[
			finding(1, "odd"),
			finding(2, "even"),
			finding(3, "odd"),
			other,
			finding(5, "odd"),
		]),
		[
			(1, Some("also at 3:5 5:5".to_owned())),
			(2, None),
			(4, None),
		]
	);
}

#[test]
fn only_10_places_are_named() {
	let finding_list: Vec<Finding> = (1..=14).map(|line| finding(line, "odd")).collect();
	let group_list = FindingGroup::list(finding_list.iter().collect());
	let text = group_list[0].also_text().unwrap();

	assert!(text.ends_with(" 11:5 +3"), "{text}");
	assert_eq!((group_list[0].count(), group_list[0].hidden()), (14, 3));
}

#[test]
fn other_detail_is_another_problem() {
	let detailed = Finding {
		detail: Some("expected `u8`".to_owned()),
		..finding(2, "odd")
	};
	assert_eq!(told(&[finding(1, "odd"), detailed]).len(), 2);
}
