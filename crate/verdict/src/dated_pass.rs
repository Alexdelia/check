use std::time::Duration;

use jiff::Timestamp;
use once::Key;

use crate::unit_key;

const STEP_COUNT: u8 = 16;

fn number(limit: Duration, now: Timestamp) -> Option<i128> {
	let step = i128::try_from(limit.as_nanos())
		.ok()?
		.checked_div(i128::from(STEP_COUNT))?;
	now.as_nanosecond().checked_div_euclid(step)
}

pub(crate) fn step_now(generation: &Key, limit: Duration, now: Timestamp) -> Option<Key> {
	number(limit, now).map(|number| unit_key::dated_step(generation, number))
}

pub(crate) fn young_step_list(generation: &Key, limit: Duration, now: Timestamp) -> Vec<Key> {
	let Some(newest) = number(limit, now) else {
		return Vec::new();
	};
	(0..STEP_COUNT)
		.filter_map(|back| newest.checked_sub(i128::from(back)))
		.map(|number| unit_key::dated_step(generation, number))
		.collect()
}
