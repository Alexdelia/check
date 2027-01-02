use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use tree::Stamp;

use crate::recorder::Recorder;
use crate::{Access, NameTable, Refused, TestCall, Unseen};

const LONGEST_NAME: usize = 200;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Trace {
	pub access_map: BTreeMap<PathBuf, Access>,
	pub created_set: BTreeSet<PathBuf>,
	pub first_listing_map: BTreeMap<PathBuf, NameTable>,
	pub first_own_map: BTreeMap<PathBuf, Stamp>,
	pub first_seen_map: BTreeMap<PathBuf, Stamp>,
	pub modified_set: BTreeSet<PathBuf>,
	pub overwritten_set: BTreeSet<PathBuf>,
	pub refused_set: BTreeSet<Refused>,
	pub replaced_set: BTreeSet<PathBuf>,
	pub test_call_list: Vec<TestCall>,
	pub unseen_list: Vec<Unseen>,
	pub written_set: BTreeSet<PathBuf>,
}

impl Trace {
	pub fn read<Source>(mut source: Source, directory: &Path) -> io::Result<Self>
	where
		Source: BufRead,
	{
		let mut recorder = Recorder::new(directory.as_os_str().as_bytes());
		let mut line = Vec::new();
		while source.read_until(b'\n', &mut line)? > 0 {
			match line.strip_suffix(b"\n") {
				Some(whole) => recorder.line(whole)?,
				None => return Err(unusable("the last line is cut:", &line)),
			}
			line.clear();
		}
		recorder.into_trace()
	}
}

pub(crate) fn unusable(reason: &str, name: &[u8]) -> io::Error {
	let start = name.get(..LONGEST_NAME).unwrap_or(name);
	let text = String::from_utf8_lossy(start);
	io::Error::new(
		ErrorKind::InvalidData,
		format!("trace not usable: {reason} {text}")
			.trim_end()
			.to_owned(),
	)
}
