use std::fs;

use crate::watch::door::link_text;
use crate::watch::thread_status::handled_set;

const PROCESS: &str = "Pid:";
const PROCESSOR_TIME: &str = "Max cpu time";
const UNLIMITED: &str = "unlimited";

pub(crate) fn has_a_time_limit(process: u32) -> bool {
	let Ok(text) = fs::read_to_string(format!("/proc/{process}/limits")) else {
		return true;
	};
	!text
		.lines()
		.filter_map(|line| line.strip_prefix(PROCESSOR_TIME))
		.any(|limit| limit.trim_start().starts_with(UNLIMITED))
}

pub(crate) fn is_in_own_process_space(thread: u32) -> bool {
	let own = link_text(b"/proc/thread-self/ns/pid");
	own.is_some() && own == link_text(format!("/proc/{thread}/ns/pid").as_bytes())
}

pub(crate) fn may_handle(process: u32, signal: u64) -> bool {
	let Some(place) = signal
		.checked_sub(1)
		.and_then(|before| u32::try_from(before).ok())
	else {
		return false;
	};
	handled_set(process).is_none_or(|set| set.checked_shr(place).unwrap_or_default() & 1 == 1)
}

pub(crate) fn process_behind(thread: u32, descriptor: i32) -> Option<i32> {
	fs::read_to_string(format!("/proc/{thread}/fdinfo/{descriptor}"))
		.ok()?
		.lines()
		.find_map(|line| line.strip_prefix(PROCESS))?
		.trim()
		.parse()
		.ok()
}
