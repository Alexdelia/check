use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::ContentHash;
use tree::Stamp;

use crate::copied_stamp::copied_stamp;
use crate::recorder::Recorder;
use crate::{Access, Annex, Refused, Unseen};

const LONGEST_NAME: usize = 200;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Trace {
	pub access_map: BTreeMap<PathBuf, Access>,
	pub created_set: BTreeSet<PathBuf>,
	pub first_listing_map: BTreeMap<PathBuf, ContentHash>,
	pub first_own_map: BTreeMap<PathBuf, Stamp>,
	pub first_seen_map: BTreeMap<PathBuf, Stamp>,
	pub modified_set: BTreeSet<PathBuf>,
	pub refused_set: BTreeSet<Refused>,
	pub replaced_set: BTreeSet<PathBuf>,
	pub unseen_list: Vec<Unseen>,
	pub written_set: BTreeSet<PathBuf>,
}

impl Trace {
	#[must_use]
	pub fn annexed(&self, annex: &Annex) -> Self {
		let mut access_map: BTreeMap<PathBuf, Access> = BTreeMap::new();
		for (path, access) in &self.access_map {
			let place = annex
				.origin_of(path, *access)
				.unwrap_or_else(|| path.clone());
			let strongest = access_map
				.get(&place)
				.map_or(*access, |known| known.stronger(*access));
			let _: Option<Access> = access_map.insert(place, strongest);
		}
		Self {
			access_map,
			first_listing_map: annexed_map(&self.first_listing_map, annex, |path, _, first| {
				(!annex.is_copied(path)).then_some(first)
			}),
			first_own_map: annexed_map(&self.first_own_map, annex, |path, _, first| {
				(!annex.is_copied_name(path)).then_some(first)
			}),
			first_seen_map: annexed_map(&self.first_seen_map, annex, |path, origin, first| {
				if annex.is_copied(path) {
					copied_stamp(path, origin)
				} else {
					Some(first)
				}
			}),
			..self.clone()
		}
	}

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

fn annexed_map<Value>(
	first_map: &BTreeMap<PathBuf, Value>,
	annex: &Annex,
	of_origin: impl Fn(&Path, &Path, Value) -> Option<Value>,
) -> BTreeMap<PathBuf, Value>
where
	Value: Copy,
{
	first_map
		.iter()
		.filter_map(|(path, first)| {
			let Some(origin) = annex.origin_of(path, Access::Stat) else {
				return Some((path.clone(), *first));
			};
			let found = of_origin(path, &origin, *first)?;
			Some((origin, found))
		})
		.collect()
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
