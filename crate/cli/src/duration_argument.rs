use std::time::Duration;

use cli_core::config::parse_duration;

const EXPECTED: &str = "expected a duration over 0 such as 90s, 5m or 7d";

pub(crate) fn duration_argument(text: &str) -> Result<Duration, String> {
	parse_duration(text)
		.filter(|duration| !duration.is_zero())
		.ok_or_else(|| EXPECTED.to_owned())
}
