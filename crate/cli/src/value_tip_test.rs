use crate::value_tip::without_value_tip;

#[test]
fn only_the_tip_that_leads_to_a_second_error_is_dropped() {
	assert_eq!(
		without_value_tip(
			"error: unexpected argument '-d' found\n\n  tip: to pass '-d' as a value, use '-- -d'\n\nUsage: check\n"
		),
		"error: unexpected argument '-d' found\n\nUsage: check\n"
	);
	let near = "error: a\n\n  tip: a similar argument exists: '--force'\n\nUsage: check\n";
	assert_eq!(without_value_tip(near), near);
}
