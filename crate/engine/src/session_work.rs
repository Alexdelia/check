use std::fs;
use std::time::Duration;

use capture::Call;

const FIRST_TIME_FIELD: usize = 11;
const SESSION_FIELD: usize = 3;
const SILENT_BUILDER_LIST: [&str; 2] = ["cargo", "nix"];
const TEST_STEP: &str = "test";
const TICK_PER_SECOND: u64 = 100;
const TIME_FIELD_COUNT: usize = 4;

pub(crate) fn is_silent_builder(label: &str, call: &Call) -> bool {
	let name = call
		.argv()
		.first()
		.map_or_else(String::new, |word| word.to_string_lossy().into_owned());
	let program = name.rsplit('/').next().unwrap_or_default();
	label != TEST_STEP && SILENT_BUILDER_LIST.contains(&program)
}

pub(crate) fn session_work(leader: u32) -> Duration {
	let tick: u64 = fs::read_dir("/proc")
		.into_iter()
		.flatten()
		.flatten()
		.filter(|entry| {
			entry
				.file_name()
				.to_string_lossy()
				.bytes()
				.all(|byte| byte.is_ascii_digit())
		})
		.filter_map(|entry| fs::read_to_string(entry.path().join("stat")).ok())
		.filter_map(|stat| tick_in(&stat, leader))
		.sum();
	Duration::from_millis(tick.saturating_mul(1000).div_euclid(TICK_PER_SECOND))
}

pub(crate) fn tick_in(stat: &str, leader: u32) -> Option<u64> {
	let (_, rest) = stat.rsplit_once(')')?;
	let field_list: Vec<&str> = rest.split_whitespace().collect();
	if *field_list.get(SESSION_FIELD)? != leader.to_string() {
		return None;
	}
	Some(
		field_list
			.iter()
			.skip(FIRST_TIME_FIELD)
			.take(TIME_FIELD_COUNT)
			.filter_map(|field| field.parse::<u64>().ok())
			.sum(),
	)
}
