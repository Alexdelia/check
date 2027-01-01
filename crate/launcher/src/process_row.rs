use std::fs::{self, File};
use std::io::Read as _;

use rustix::process::{Pid, test_kill_process_group};

const ENDED_LIST: [&str; 3] = ["X", "Z", "x"];
const IMAGE_LIST: [usize; 3] = [25, 44, 45];
const LONGEST_ROW: usize = 1024;
const PARENT: usize = 1;
const SESSION: usize = 3;
const START: usize = 19;
const STATE: usize = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessRow {
	pub has_ended: bool,
	pub image: [u64; 3],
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
	pub fn left_by(leader: u32) -> Vec<Self> {
		let has_member = Pid::from_raw(leader.cast_signed())
			.is_some_and(|group| test_kill_process_group(group).is_ok());
		if !has_member {
			return Vec::new();
		}
		Self::all()
			.into_iter()
			.filter(|row| row.session == leader && row.number != leader && !row.has_ended)
			.collect()
	}

	#[must_use]
	pub fn of(number: u32) -> Option<Self> {
		let mut text = Vec::with_capacity(LONGEST_ROW);
		let _length = File::open(format!("/proc/{number}/stat"))
			.ok()?
			.read_to_end(&mut text)
			.ok()?;
		Self::parse(number, &String::from_utf8_lossy(&text))
	}

	pub(crate) fn parse(number: u32, text: &str) -> Option<Self> {
		let (_, after_name) = text.rsplit_once(')')?;
		let word_list: Vec<&str> = after_name.split_whitespace().collect();
		Some(Self {
			has_ended: ENDED_LIST.contains(word_list.get(STATE)?),
			image: IMAGE_LIST
				.map(|at| word_list.get(at)?.parse().ok())
				.map(Option::unwrap_or_default),
			number,
			parent: word_list.get(PARENT)?.parse().ok()?,
			session: word_list.get(SESSION)?.parse().ok()?,
			start: word_list.get(START)?.parse().ok()?,
		})
	}
}
