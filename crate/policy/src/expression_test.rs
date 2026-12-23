use std::sync::Arc;

use crate::expression::compiled;
use crate::pattern_error;

#[test]
fn pattern_error_is_the_reason_on_one_line() {
	assert_eq!(pattern_error("a+"), None);
	assert_eq!(
		pattern_error("a(b"),
		Some("invalid regex: unclosed group".to_owned())
	);
	assert!(!pattern_error(r"\p{Nope}").unwrap().contains('\n'));
}

#[test]
fn pattern_error_names_a_pattern_too_large_to_compile() {
	let reason = pattern_error("a{1000}{1000}{100}").unwrap();
	assert!(reason.starts_with("invalid regex: "), "{reason}");
	assert!(!reason.contains('\n'), "{reason}");
}

#[test]
fn compiled_keeps_one_regex_per_pattern() {
	assert!(Arc::ptr_eq(&compiled("kept"), &compiled("kept")));
	assert!(!Arc::ptr_eq(&compiled("kept"), &compiled("other")));
}
