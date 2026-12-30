use crate::OutsideInput;

fn input_of(any_view: &str, disk_only: &str) -> OutsideInput {
	let mut input = OutsideInput::default();
	input.insert(any_view.to_owned(), false);
	input.insert(disk_only.to_owned(), true);
	input
}

#[test]
fn names_are_kept_apart_by_view_and_joined() {
	assert!(OutsideInput::default().is_empty());
	let input = input_of("above", "ignored");
	assert!(!input.is_empty());
	assert!(input.contains("above") && input.contains("ignored"));
	assert!(!input.contains("other"));

	let both = input.with(&input_of("other", "ignored"));

	assert_eq!(both.any_view_set.len(), 2);
	assert_eq!(both.disk_only_set.len(), 1);
}
