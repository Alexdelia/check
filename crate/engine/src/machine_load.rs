use std::fs;
use std::thread::available_parallelism;

const LOAD_FILE: &str = "/proc/loadavg";

pub(crate) fn load_text() -> Option<String> {
	told_load(
		&fs::read_to_string(LOAD_FILE).ok()?,
		available_parallelism().ok()?.get(),
	)
}

pub(crate) fn told_load(text: &str, processor_count: usize) -> Option<String> {
	let load: f64 = text.split(' ').next()?.parse().ok()?;
	Some(format!("load {load:.0} on {processor_count} processors"))
}
