use crate::batch::{batch_list, halves, share};

#[test]
fn share_spreads_over_the_permits_without_starting_a_process_per_file() {
	let cases = [
		(0, 8, 4),
		(5, 8, 4),
		(100, 8, 13),
		(100, 1, 100),
		(10, 0, 10),
	];
	for (file_count, permit_count, expected) in cases {
		assert_eq!(
			share(file_count, permit_count),
			expected,
			"{file_count} on {permit_count}"
		);
	}
}

#[test]
fn batch_ends_at_its_count_or_at_its_bytes() {
	assert_eq!(
		batch_list(vec!["a", "b", "c", "d", "e"], 2, |_| 1),
		[vec!["a", "b"], vec!["c", "d"], vec!["e"]]
	);
	assert_eq!(
		batch_list(vec![60_usize, 60, 10, 200, 10], 9, |size| size * 1024),
		[vec![60], vec![60, 10], vec![200], vec![10]]
	);
	assert_eq!(batch_list(vec!["a", "b"], 0, |_| 1), [["a"], ["b"]]);
	assert_eq!(
		batch_list(Vec::<u8>::new(), 4, |_| 1),
		Vec::<Vec<u8>>::new()
	);
}

#[test]
fn halves_lose_nothing_and_are_never_empty_from_2_files() {
	assert_eq!(halves(vec!["a", "b", "c"]), (vec!["a", "b"], vec!["c"]));
	assert_eq!(halves(vec!["a", "b"]), (vec!["a"], vec!["b"]));
}
