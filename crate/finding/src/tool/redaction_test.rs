use crate::tool::redaction::Redaction;

fn redacted(secret_list: &[&str], text: &str) -> String {
	let mut redaction = Redaction::default();
	for secret in secret_list {
		redaction.add(secret);
	}
	redaction.apply(text)
}

#[test]
fn longest_known_secret_is_hidden() {
	for (secret_list, text, expected) in [
		(
			&["ab", "abcd", "abce"][..],
			"abc abcd abce",
			"REDACTEDc REDACTED REDACTED",
		),
		(&["ab", "abca", "abcz"], "abcy", "REDACTEDcy"),
		(&["ab"], "abab", "REDACTEDREDACTED"),
		(&["\u{e9}t"], "x\u{e9}t\u{e9}", "xREDACTED\u{e9}"),
		(&["", "REDACTED"], "REDACTED x", "REDACTED x"),
	] {
		assert_eq!(redacted(secret_list, text), expected, "{text}");
	}
}

#[test]
fn overlapping_secrets_leave_nothing() {
	assert_eq!(redacted(&["abc", "cdef"], "xabcdefy"), "xREDACTEDy");
	assert_eq!(redacted(&["abcdef", "cd"], "xabcdefy"), "xREDACTEDy");
}

#[test]
fn long_line_of_a_secret_is_a_secret() {
	assert_eq!(
		redacted(&["BEGIN-KEY\n  12345678\nEND"], "12345678 END"),
		"REDACTED END"
	);
}
