use std::fs::File;
use std::io::Read as _;

const EFFECTIVE: &str = "CapEff:";
const FILTER: &str = "Seccomp_filters:";
const HANDLED: &str = "SigCgt:";
const HEXADECIMAL: u32 = 16;
const LONGEST_STATUS: usize = 4096;
const MODE: &str = "Seccomp:";
const PROCESS: &str = "Tgid:";

pub(crate) fn has_capability(thread: u32, bit: u32) -> bool {
	field(thread, EFFECTIVE)
		.and_then(|text| u64::from_str_radix(&text, HEXADECIMAL).ok())
		.is_none_or(|set| set.checked_shr(bit).unwrap_or_default() & 1 == 1)
}

fn field(thread: u32, name: &str) -> Option<String> {
	let mut text = String::with_capacity(LONGEST_STATUS);
	let _length = File::open(format!("/proc/{thread}/status"))
		.ok()?
		.read_to_string(&mut text)
		.ok()?;
	text.lines()
		.find_map(|line| line.strip_prefix(name))
		.map(|value| value.trim().to_owned())
}

pub(crate) fn filter_count(thread: u32) -> u32 {
	field(thread, FILTER)
		.or_else(|| field(thread, MODE))
		.and_then(|text| text.parse().ok())
		.unwrap_or_default()
}

pub(crate) fn handled_set(process: u32) -> Option<u64> {
	u64::from_str_radix(&field(process, HANDLED)?, HEXADECIMAL).ok()
}

pub(crate) fn process_of(thread: u32) -> u32 {
	field(thread, PROCESS)
		.and_then(|text| text.parse().ok())
		.unwrap_or(thread)
}
