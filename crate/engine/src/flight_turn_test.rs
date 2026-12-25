use std::time::Duration;

use crate::flight_turn::duration_text;

#[test]
fn duration_is_told_in_its_2_largest_units() {
	assert_eq!(
		[300, 20_000, 540_000, 545_000]
			.map(|millisecond| duration_text(Duration::from_millis(millisecond))),
		["300ms", "20s", "9m", "9m 5s"]
	);
}
