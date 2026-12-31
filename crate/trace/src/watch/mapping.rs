use std::fs;

const HEXADECIMAL: u32 = 16;

pub(crate) fn is_mapped(thread: u32, address: u64) -> bool {
	fs::read_to_string(format!("/proc/{thread}/maps")).map_or(true, |text| holds(&text, address))
}

pub(crate) fn holds(text: &str, address: u64) -> bool {
	text.lines()
		.filter_map(|line| line.split_whitespace().next()?.split_once('-'))
		.filter_map(|(start, end)| Some((number(start)?, number(end)?)))
		.any(|(start, end)| (start..end).contains(&address))
}

fn number(text: &str) -> Option<u64> {
	u64::from_str_radix(text, HEXADECIMAL).ok()
}
