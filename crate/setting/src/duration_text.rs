use std::time::Duration;

const SECOND_PER_UNIT: [(char, u64); 4] = [('s', 1), ('m', 60), ('h', 3_600), ('d', 86_400)];

#[must_use]
pub(crate) fn duration(text: &str) -> Option<Duration> {
	SECOND_PER_UNIT.iter().find_map(|&(unit, second)| {
		let digit_string = text.strip_suffix(unit)?;
		if !digit_string.bytes().all(|byte| byte.is_ascii_digit()) {
			return None;
		}
		let amount: u64 = digit_string.parse().ok()?;
		amount
			.checked_mul(second)
			.filter(|&total| total > 0)
			.map(Duration::from_secs)
	})
}
