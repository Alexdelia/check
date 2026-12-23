use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::interpreter::interpreter;
use crate::never_input::is_never_input;
use crate::recorded_input::RecordedInput;
use crate::state::{Fingerprint, State};
use crate::survey::{Survey, named_error};
use crate::{Access, Place, Trace};

#[derive(Debug)]
pub(crate) struct Recording<'place> {
	access_map: BTreeMap<PathBuf, Access>,
	survey: Survey<'place>,
	trace: &'place Trace,
}

impl<'place> Recording<'place> {
	fn add(&mut self, absolute: &Path, access: Access) -> Option<PathBuf> {
		let stored = self.survey.stored(absolute);
		if is_never_input(absolute.as_os_str().as_bytes()) || self.survey.is_ignored(&stored) {
			return None;
		}
		let strongest = self
			.access_map
			.get(&stored)
			.map_or(access, |known| known.stronger(access));
		let _: Option<Access> = self.access_map.insert(stored.clone(), strongest);
		Some(stored)
	}

	fn add_with_real_name(&mut self, path: &Path, access: Access) {
		let Some(stored) = self.add(path, access) else {
			return;
		};
		let absolute = self.survey.absolute(&stored);
		let real = self.survey.real(&absolute);
		drop(self.add(&real, access));
		if absolute.is_symlink()
			&& let Ok(target) = fs::canonicalize(&absolute)
		{
			drop(self.add(&target, access));
		}
	}

	fn fingerprint(
		&mut self,
		path: &Path,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<Fingerprint> {
		let fingerprint = self.survey.fingerprint(path, access, own_set)?;
		if fingerprint.answers() {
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
		let mut next_map = self.access_map.clone();
		while let Some((path, access)) = next_map.pop_first() {
			let fingerprint = self.fingerprint(&path, access, own_set)?;
			if fingerprint.is_script()
				&& let Some(program) = self.interpreter(&path)?
				&& let Some(stored) = self.add(&program, Access::Read)
				&& input_map
					.get(&stored)
					.is_none_or(|known: &Fingerprint| known.access != Access::Read)
			{
				let _: Option<Access> = next_map.insert(stored, Access::Read);
			}
			drop(input_map.insert(path, fingerprint));
		}
		Ok(input_map)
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

	fn listed_set(&mut self) -> BTreeSet<PathBuf> {
		let trace = self.trace;
		trace
			.access_map
			.iter()
			.filter(|entry| *entry.1 == Access::List)
			.map(|entry| self.survey.real_folder(entry.0))
			.collect()
	}

	pub(crate) fn new(trace: &'place Trace, place: &'place Place<'place>) -> Self {
		Self {
			access_map: BTreeMap::new(),
			survey: Survey::new(place),
			trace,
		}
	}

	fn own_entry(&mut self, written: &Path, listed_set: &BTreeSet<PathBuf>) -> Option<PathBuf> {
		let real_folder = self.survey.real_folder(written.parent()?);
		if !listed_set.contains(&real_folder) {
			return None;
		}
		let real = real_folder.join(written.file_name()?);
		let stored = self.survey.stored(&real);
		let is_own = fs::symlink_metadata(&real).is_ok()
			&& !self.is_input(&stored)
			&& !self.survey.is_ignored(&stored);
		is_own.then_some(stored)
	}

	fn own_set(&mut self) -> BTreeSet<PathBuf> {
		let trace = self.trace;
		let listed_set = self.listed_set();
		trace
			.written_set
			.iter()
			.filter_map(|written| self.own_entry(written, &listed_set))
			.collect()
	}

	pub(crate) fn recorded(mut self) -> io::Result<RecordedInput> {
		let trace = self.trace;
		for (path, access) in &trace.access_map {
			self.add_with_real_name(path, *access);
		}
		let own_set = self.own_set();
		let input_map = self.input_map(&own_set)?;
		Ok(RecordedInput::of_part(input_map, own_set))
	}
}

fn unusable_input(path: &Path, state: &State) -> io::Error {
	let (kind, reason) = if *state == State::Refused {
		(ErrorKind::PermissionDenied, "cannot be read")
	} else {
		(ErrorKind::NotFound, "changed since the program used it")
	};
	io::Error::new(kind, format!("{path}: {reason}", path = path.display()))
}
