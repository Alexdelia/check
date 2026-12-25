use std::time::Duration;

use crate::duration_argument::duration_argument;

#[test]
fn a_unit_is_read() {
	assert_eq!(duration_argument("90s"), Ok(Duration::from_secs(90)));
	assert_eq!(duration_argument("5m"), Ok(Duration::from_mins(5)));
	assert_eq!(duration_argument("7d"), Ok(Duration::from_hours(168)));
}

#[test]
fn anything_else_is_refused() {
	for text in ["", "0s", "5", "-1s", "soon", "99999999999999999999d"] {
		assert!(duration_argument(text).is_err(), "{text}");
	}
}
