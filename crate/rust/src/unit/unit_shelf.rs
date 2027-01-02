use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, FileTimes};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use once::KeyEncoder;
use trace::{Access, Part, Place, RecordedInput};
use tree::Tree;

use crate::unit::member::{Member, Membership};
use crate::unit::unit_listing::unit_listing;
use crate::unit::unit_order::UnitOrder;
use crate::unit::unit_part::{ProcessPart, process_list};
use crate::unit::unit_place::UnitPlace;
use crate::unit::unit_record::{ListedText, UnitRecord, state_map};
use crate::unit::unit_source::UnitSource;

const CLOCK_STEP: Duration = Duration::from_millis(20);
const DOMAIN: &str = "check listed file of a unit";
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct UnitShelf<'run> {
	pub membership: &'run Membership,
	pub place: &'run Place<'run>,
	pub target_dir: &'run Path,
	pub tree: &'run Tree,
}

impl UnitShelf<'_> {
	#[must_use]
	pub fn input(&self, part_list: &[Part]) -> Option<RecordedInput> {
		let unit_list = self.unit_list().ok()?;
		let own_list: Vec<&UnitPlace> = unit_list
			.iter()
			.filter(|(unit, member)| unit.is_done() && !self.source(unit, member).is_foreign())
			.map(|(unit, _)| unit)
			.collect();
		let unit_input = own_list.iter().map(|unit| {
			UnitRecord::read(unit)
				.filter(|record| record.is_traced)
				.map(|record| record.input)
		});
		let process_list = process_list(part_list);
		let other_input = process_list
			.iter()
			.filter(|process| !own_list.iter().any(|unit| process.is_of(unit)))
			.map(|process| process.input(self.place));
		let input_list = unit_input.chain(other_input).collect::<Option<Vec<_>>>()?;
		joined(input_list).filter(|_| !part_list.is_empty())
	}

	fn listed_text(&self, folder: &Path) -> ListedText {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		for (path, entry) in self
			.tree
			.iter()
			.filter(|(path, _)| path.starts_with(folder))
		{
			encoder.push_byte_list(path.as_os_str().as_bytes());
			encoder.push_byte_list(entry.id.as_bytes());
		}
		ListedText {
			folder: folder.to_path_buf(),
			text: encoder.key().to_string(),
		}
	}

	fn of_member(&self, whole_list: Vec<UnitPlace>) -> Vec<(UnitPlace, &Member)> {
		whole_list
			.into_iter()
			.filter_map(|unit| {
				let member = self
					.membership
					.member_list
					.iter()
					.find(|member| member.name == unit.package)?;
				Some((unit, member))
			})
			.collect()
	}

	#[must_use]
	pub fn path_set(&self, wanted: Access) -> BTreeSet<PathBuf> {
		self.unit_list()
			.unwrap_or_default()
			.iter()
			.filter_map(|(unit, _)| UnitRecord::read(unit))
			.flat_map(|record| {
				record
					.input
					.path_list()
					.filter(|(_, access)| *access == wanted)
					.map(|(path, _)| path.to_path_buf())
					.collect::<Vec<_>>()
			})
			.collect()
	}

	pub fn record(&self, part_list: &[Part], started: SystemTime) -> io::Result<()> {
		let process_list = process_list(part_list);
		for (unit, member) in self.unit_list()? {
			if !unit.is_done() || UnitRecord::read(&unit).is_some() {
				continue;
			}
			let source = self.source(&unit, member);
			if source.is_foreign() {
				continue;
			}
			let record = self.recorded(&source, &process_list)?;
			let has_moved = record
				.input
				.path_list()
				.any(|(path, _)| is_changed_since(&self.place.root.join(path), started));
			if !has_moved {
				record.keep(&unit)?;
			}
		}
		Ok(())
	}

	fn recorded(
		&self,
		source: &UnitSource<'_>,
		process_list: &[ProcessPart<'_>],
	) -> io::Result<UnitRecord> {
		let told = RecordedInput::of_path_list(&source.path_list(), self.place)?;
		let traced = traced_input(source.unit, process_list, self.place)
			.and_then(|seen| seen.joined(told.clone()));
		let member = source.member;
		let is_document = source.unit.document_name().is_some();
		let root = self.place.root;
		let package = member
			.directory
			.strip_prefix(root)
			.unwrap_or(&member.directory);
		let is_traced = traced.is_some();
		let listed = (!is_traced && (member.runs_code || is_document)).then(|| {
			self.listed_text(if member.runs_code {
				Path::new("")
			} else {
				package
			})
		});
		Ok(UnitRecord {
			input: traced.unwrap_or(told),
			is_traced,
			listed,
			state_map: state_map(source.unit)?,
		})
	}

	pub fn settle(&self, moment: SystemTime, is_forced: bool) -> io::Result<()> {
		let mut text_map: BTreeMap<PathBuf, ListedText> = BTreeMap::new();
		let whole_list = unit_listing(self.target_dir)?;
		let order = UnitOrder::of(whole_list.iter());
		for (unit, member) in self.of_member(whole_list) {
			let record = UnitRecord::read(&unit);
			let is_foreign = || self.source(&unit, member).is_foreign();
			if record.is_none() && is_foreign() {
				continue;
			}
			let holds = record.is_some_and(|known| {
				let is_listed_the_same = known.listed.as_ref().is_none_or(|listed| {
					text_map
						.entry(listed.folder.clone())
						.or_insert_with(|| self.listed_text(&listed.folder))
						== listed
				});
				is_listed_the_same && matches!(known.input.difference(self.place), Ok(None))
			});
			if holds && !is_forced && !order.is_behind(&unit) {
				renewed(&unit, moment)?;
			} else {
				unit.make_old()?;
			}
		}
		Ok(())
	}

	fn source<'call>(
		&'call self,
		unit: &'call UnitPlace,
		member: &'call Member,
	) -> UnitSource<'call> {
		UnitSource {
			member,
			root: &self.membership.root,
			target_dir: self.target_dir,
			unit,
		}
	}

	fn unit_list(&self) -> io::Result<Vec<(UnitPlace, &Member)>> {
		unit_listing(self.target_dir).map(|whole_list| self.of_member(whole_list))
	}
}

fn is_changed_since(path: &Path, started: SystemTime) -> bool {
	fs::symlink_metadata(path).is_ok_and(|metadata| {
		let second = u64::try_from(metadata.ctime()).unwrap_or_default();
		let nanosecond = u32::try_from(metadata.ctime_nsec()).unwrap_or_default();
		let changed = UNIX_EPOCH.checked_add(Duration::new(second, nanosecond));
		let limit = started.checked_sub(CLOCK_STEP);
		!metadata.is_dir() && changed.zip(limit).is_none_or(|(at, from)| at >= from)
	})
}

fn joined(input_list: Vec<RecordedInput>) -> Option<RecordedInput> {
	let mut rest = input_list.into_iter();
	let first = rest.next()?;
	rest.try_fold(first, RecordedInput::joined)
}

fn traced_input(
	unit: &UnitPlace,
	process_list: &[ProcessPart<'_>],
	place: &Place<'_>,
) -> Option<RecordedInput> {
	let input_list = process_list
		.iter()
		.filter(|process| process.is_of(unit))
		.map(|process| process.input(place))
		.collect::<Option<Vec<_>>>()?;
	joined(input_list)
}

fn renewed(unit: &UnitPlace, moment: SystemTime) -> io::Result<()> {
	let Some(record) = UnitRecord::read(unit) else {
		return unit.make_old();
	};
	for path in unit.file_list()? {
		if path
			.symlink_metadata()
			.is_ok_and(|metadata| metadata.is_file())
		{
			File::open(&path)?.set_times(FileTimes::new().set_modified(moment))?;
		}
	}
	UnitRecord {
		state_map: state_map(unit)?,
		..record
	}
	.keep(unit)
}
