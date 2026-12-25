use std::time::Duration;

use crate::duration_text::duration;

#[test]
fn each_unit() {
	assert_eq!(duration("90s"), Some(Duration::from_secs(90)));
	assert_eq!(duration("10m"), Some(Duration::from_mins(10)));
	assert_eq!(duration("24h"), Some(Duration::from_hours(24)));
	assert_eq!(duration("7d"), Some(Duration::from_hours(168)));
}

#[test]
fn garbage_and_zero() {
	for text in [
		"",
		"0",
		"0s",
		"0d",
		"10",
		"s",
		"+1s",
		"-1s",
		"1.5h",
		"1 h",
		"1h30m",
		"10ms",
		"1H",
		"99999999999999999999s",
		"18446744073709551615d",
	] {
		assert_eq!(duration(text), None, "{text}");
	}
}
