use crate::test_support::{NOW, Scratch, key};

#[test]
fn count_of_a_unit_is_kept_until_it_changes() {
	let scratch = Scratch::new();
	let store = scratch.store();
	let (one, two) = (key("one"), key("two"));
	assert_eq!(store.left_out_count(&[one, two], NOW).unwrap(), 0);
	store.keep_left_out(&one, 0, NOW).unwrap();
	assert_eq!(scratch.file_count(), 0);
	store.keep_left_out(&one, 2, NOW).unwrap();
	store.keep_left_out(&two, 3, NOW).unwrap();
	assert_eq!(store.left_out_count(&[one], NOW).unwrap(), 2);
	assert_eq!(store.left_out_count(&[one, two], NOW).unwrap(), 5);
	store.keep_left_out(&one, 0, NOW).unwrap();
	assert_eq!(store.left_out_count(&[one, two], NOW).unwrap(), 3);
}
