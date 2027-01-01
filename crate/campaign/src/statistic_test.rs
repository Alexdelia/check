use crate::statistic::{mean, median, percentile};

#[test]
fn numbers_of_a_list() {
	let number_list = [9, 1, 3, 7, 5, 2, 4, 6, 8, 100];
	assert_eq!(median(&number_list), Some(5));
	assert_eq!(mean(&number_list), Some(14));
	assert_eq!(percentile(&number_list, 90), Some(9));
	assert_eq!(percentile(&number_list, 100), Some(100));
	assert_eq!(median(&[3]), Some(3));
}

#[test]
fn nothing_has_no_number() {
	assert_eq!(median(&[]), None);
	assert_eq!(mean(&[]), None);
}
