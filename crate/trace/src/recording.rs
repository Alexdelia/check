use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::inode::{Inode, shared_set};
use crate::interpreter::interpreter;
use crate::never_input::{is_in_store, is_never_input};
use crate::recorded_input::{RecordedInput, RecordedPart};
use crate::repository::is_exclude_file;
use crate::state::{Fingerprint, State};
use crate::survey::{Survey, named_error};
use crate::way::Way;
use crate::{Access, Place, Trace};

#[derive(Debug)]
pub(crate) struct Recording<'place> {
	access_map: BTreeMap<PathBuf, Access>,
	next_map: BTreeMap<PathBuf, Access>,
	own_answer_set: BTreeSet<PathBuf>,
	shared_set: BTreeSet<Inode>,
	survey: Survey<'place>,
	trace: &'place Trace,
	written_set: BTreeSet<PathBuf>,
}

impl<'place> Recording<'place> {
	fn add(&mut self, absolute: &Path, access: Access) -> Option<PathBuf> {
		let stored = self.survey.stored(absolute);
		if is_never_input(absolute.as_os_str().as_bytes()) || self.is_left_out(&stored) {
			return None;
		}
		let known = self.access_map.get(&stored).copied();
		let strongest = known.map_or(access, |used| used.stronger(access));
		if known != Some(strongest) {
			let _: Option<Access> = self.access_map.insert(stored.clone(), strongest);
			let _: Option<Access> = self.next_map.insert(stored.clone(), strongest);
		}
		Some(stored)
	}

	fn add_link_list(&mut self, way: &Way) {
		let ends_in_store = is_in_store(&way.end);
		for link in &way.link_set {
			if !ends_in_store || self.survey.stored(link).is_relative() {
				drop(self.add(link, Access::Stat));
			}
		}
	}

	fn add_own_answer(&mut self, path: &Path, entry: &Way) {
		self.add_link_list(entry);
		for name in [path, &entry.end] {
			if let Some(stored) = self.add(name, Access::Absent) {
				let _: bool = self.own_answer_set.insert(stored);
			}
		}
	}

	fn add_use(&mut self, path: &Path, access: Access) -> io::Result<()> {
		let entry = self.survey.entry(path);
		let way = self.survey.way(path);
		let is_written = self.is_written(&entry.end) || self.is_written(&way.end);
		if is_written && access == Access::Absent {
			self.add_own_answer(path, &entry);
			return Ok(());
		}
		if is_written || self.is_shared_with_a_written_file(&way.end) {
			self.refuse_hidden_change(path)?;
		}
		let is_absent = access == Access::Absent;
		if !self.is_left_out(&self.survey.stored(&entry.end)) && (is_absent || !entry.is_guessed) {
			drop(self.add(path, access));
		}
		if !is_absent || !entry.is_guessed {
			drop(self.add(&entry.end, access));
		}
		if way.end != entry.end {
			let is_there = fs::symlink_metadata(&way.end).is_ok();
			drop(self.add(&way.end, if is_there { access } else { Access::Absent }));
		}
		self.add_link_list(&way);
		Ok(())
	}

	fn fingerprint(
		&mut self,
		path: &Path,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<Fingerprint> {
		let fingerprint = self.survey.fingerprint(path, access, own_set)?;
		if fingerprint.answers() || self.own_answer_set.contains(path) {
			Ok(fingerprint)
		} else if access == Access::Absent {
			Ok(Fingerprint::new(access, State::Absent))
		} else {
			Err(unusable_input(path, &fingerprint.state))
		}
	}

	fn input_map(
		&mut self,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<BTreeMap<PathBuf, Fingerprint>> {
		let mut input_map = BTreeMap::new();
		while let Some((path, access)) = self.next_map.pop_first() {
			let fingerprint = self.fingerprint(&path, access, own_set)?;
			if fingerprint.is_program_text()
				&& let Some(program) = self.interpreter(&path)?
			{
				let is_there = fs::symlink_metadata(&program).is_ok();
				self.add_use(
					&program,
					if is_there {
						Access::Read
					} else {
						Access::Absent
					},
				)?;
			}
			drop(input_map.insert(path, fingerprint));
		}
		Ok(without_the_inside_of_nothing(input_map))
	}

	fn interpreter(&self, stored: &Path) -> io::Result<Option<PathBuf>> {
		let absolute = self.survey.absolute(stored);
		interpreter(&absolute).map_err(|error| named_error(&absolute, &error))
	}

	fn is_input(&self, stored: &Path) -> bool {
		self.access_map
			.get(stored)
			.is_some_and(|access| *access != Access::Absent)
	}

	fn is_left_out(&self, stored: &Path) -> bool {
		self.survey.is_ignored(stored) && !is_exclude_file(stored)
	}

	fn is_shared_with_a_written_file(&self, real: &Path) -> bool {
		!self.shared_set.is_empty()
			&& !self.is_left_out(&self.survey.stored(real))
			&& Inode::of_shared_file(real).is_some_and(|inode| self.shared_set.contains(&inode))
	}

	fn is_written(&self, real: &Path) -> bool {
		self.written_set.contains(real) && !self.is_left_out(&self.survey.stored(real))
	}

	fn listed_set(&mut self) -> BTreeSet<PathBuf> {
		let trace = self.trace;
		let own_folder_list = self
			.own_answer_set
			.iter()
			.map(|stored| self.survey.absolute(stored));
		trace
			.access_map
			.iter()
			.filter(|entry| *entry.1 == Access::List)
			.map(|entry| entry.0.clone())
			.chain(own_folder_list)
			.collect::<Vec<_>>()
			.iter()
			.map(|folder| self.survey.real_folder(folder))
			.collect()
	}

	pub(crate) fn new(trace: &'place Trace, place: &'place Place<'place>) -> Self {
		let mut survey = Survey::new(place);
		let written_set: BTreeSet<PathBuf> = trace
			.written_set
			.iter()
			.map(|written| survey.entry(written).end)
			.collect();
		Self {
			access_map: BTreeMap::new(),
			next_map: BTreeMap::new(),
			own_answer_set: BTreeSet::new(),
			shared_set: shared_set(&written_set),
			survey,
			trace,
			written_set,
		}
	}

	fn own_entry(&mut self, created: &Path, listed_set: &BTreeSet<PathBuf>) -> Option<PathBuf> {
		let real = self.survey.entry(created).end;
		let stored = self.survey.stored(&real);
		let is_own = listed_set.contains(real.parent()?)
			&& fs::symlink_metadata(&real).is_ok()
			&& !self.is_input(&stored)
			&& !self.survey.is_ignored(&stored);
		is_own.then_some(stored)
	}

	fn own_set(&mut self) -> BTreeSet<PathBuf> {
		let trace = self.trace;
		let listed_set = self.listed_set();
		trace
			.created_set
			.iter()
			.filter_map(|created| self.own_entry(created, &listed_set))
			.collect()
	}

	pub(crate) fn recorded(mut self) -> io::Result<RecordedInput> {
		let trace = self.trace;
		for (path, access) in &trace.access_map {
			self.add_use(path, *access)?;
		}
		let own_set = self.own_set();
		let input_map = self.input_map(&own_set)?;
		Ok(RecordedInput::of_part(RecordedPart {
			input_map,
			own_set,
			root: self.survey.real_root().to_path_buf(),
		}))
	}

	fn refuse_hidden_change(&self, path: &Path) -> io::Result<()> {
		if self.trace.written_set.contains(path) {
			return Ok(());
		}
		Err(changed_under_another_name(path))
	}
}

fn changed_under_another_name(path: &Path) -> io::Error {
	io::Error::new(
		ErrorKind::InvalidData,
		format!(
			"{path}: changed by the run under another name",
			path = path.display()
		),
	)
}

fn unusable_input(path: &Path, state: &State) -> io::Error {
	let (kind, reason) = if *state == State::Refused {
		(ErrorKind::PermissionDenied, "cannot be read")
	} else {
		(ErrorKind::NotFound, "changed since the program used it")
	};
	io::Error::new(kind, format!("{path}: {reason}", path = path.display()))
}

fn without_the_inside_of_nothing(
	input_map: BTreeMap<PathBuf, Fingerprint>,
) -> BTreeMap<PathBuf, Fingerprint> {
	let mut nothing: Option<PathBuf> = None;
	input_map
		.into_iter()
		.filter(|(path, fingerprint)| {
			let is_inside = nothing
				.as_ref()
				.is_some_and(|above| path.starts_with(above));
			if !is_inside && *fingerprint == Fingerprint::new(Access::Absent, State::Absent) {
				nothing = Some(path.clone());
			}
			!is_inside || fingerprint.state != State::Absent
		})
		.collect()
}
