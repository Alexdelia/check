use std::fs;

const ENDED_LIST: [&str; 3] = ["X", "Z", "x"];
const PARENT: usize = 1;
const SESSION: usize = 3;
const START: usize = 19;
const STATE: usize = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessRow {
	pub has_ended: bool,
	pub number: u32,
	pub parent: u32,
	pub session: u32,
	pub start: u64,
}

impl ProcessRow {
	#[must_use]
	pub fn all() -> Vec<Self> {
		fs::read_dir("/proc")
			.into_iter()
			.flatten()
			.filter_map(|entry| Self::of(entry.ok()?.file_name().to_str()?.parse().ok()?))
			.collect()
	}

	#[must_use]
	pub fn of(number: u32) -> Option<Self> {
		let text = fs::read(format!("/proc/{number}/stat")).ok()?;
		Self::parse(number, &String::from_utf8_lossy(&text))
	}

	pub(crate) fn parse(number: u32, text: &str) -> Option<Self> {
		let (_, after_name) = text.rsplit_once(')')?;
		let word_list: Vec<&str> = after_name.split_whitespace().collect();
		Some(Self {
			has_ended: ENDED_LIST.contains(word_list.get(STATE)?),
			number,
			parent: word_list.get(PARENT)?.parse().ok()?,
			session: word_list.get(SESSION)?.parse().ok()?,
			start: word_list.get(START)?.parse().ok()?,
		})
	}
}
