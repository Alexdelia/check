use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::absent_inside::without_the_inside_of_nothing;
use crate::counted_path::CountedPath;
use crate::inode::{Inode, shared_set};
use crate::interpreter::interpreter;
use crate::never_input::{is_in_store, is_never_input};
use crate::recorded_part::RecordedPart;
use crate::state::{Fingerprint, State};
use crate::survey::Survey;
use crate::unread_state::named_error;
use crate::unusable_input::{changed_under_another_name, unusable_input};
use crate::used_name::{NameKind, UsedName};
use crate::way::Way;
use crate::{Access, Place, Role, Trace};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Use {
	access: Access,
	is_tree: bool,
	is_way: bool,
}

#[derive(Debug)]
pub(crate) struct Recording<'place> {
	next_map: BTreeMap<UsedName, Use>,
	own_answer_set: BTreeSet<UsedName>,
	shared_set: BTreeSet<Inode>,
	survey: Survey<'place>,
	trace: &'place Trace,
	use_map: BTreeMap<UsedName, Use>,
	written_set: BTreeSet<PathBuf>,
}

impl<'place> Recording<'place> {
	fn add(&mut self, absolute: &Path, access: Access) -> io::Result<Option<UsedName>> {
		self.add_step(absolute, access, false)
	}

	fn add_counted(&mut self, counted: &CountedPath, access: Access, is_way: bool) {
		let known = self.use_map.get(&counted.name).copied();
		let strongest = known.map_or(access, |used| used.access.stronger(access));
		let used = Use {
			access: strongest,
			is_tree: counted.is_tree,
			is_way: is_way && known.is_none_or(|before| before.is_way),
		};
		if known.is_some_and(|before| (before.access, before.is_way) == (used.access, used.is_way))
		{
			return;
		}
		let _: Option<Use> = self.use_map.insert(counted.name.clone(), used);
		let _: Option<Use> = self.next_map.insert(counted.name.clone(), used);
	}

	fn add_link_list(&mut self, way: &Way) -> io::Result<()> {
		let ends_in_store = is_in_store(&way.end);
		for link in &way.link_set {
			if !ends_in_store || self.survey.root().name(link).is_relative() {
				drop(self.add_step(link, Access::Stat, true)?);
			}
		}
		Ok(())
	}

	fn add_own_answer(&mut self, path: &Path, entry: &Way) -> io::Result<()> {
		self.add_link_list(entry)?;
		for absolute in [path, &entry.end] {
			let name = self.add(absolute, Access::Absent)?;
			self.own_answer_set.extend(name);
		}
		Ok(())
	}

	fn add_step(
		&mut self,
		absolute: &Path,
		access: Access,
		is_way: bool,
	) -> io::Result<Option<UsedName>> {
		if is_never_input(absolute.as_os_str().as_bytes()) || self.is_left_out(absolute, access) {
			return Ok(None);
		}
		let Some(counted) = self.survey.counted(absolute, access)? else {
			return Ok(None);
		};
		if counted.name.kind == NameKind::Program && absolute.is_symlink() {
			let link = self.survey.root().name(absolute);
			self.add_counted(
				&CountedPath::environment(NameKind::Path, link),
				Access::Stat,
				true,
			);
		}
		self.add_counted(&counted, access, is_way);
		Ok(Some(counted.name))
	}

	fn add_use(&mut self, path: &Path, access: Access) -> io::Result<()> {
		let entry = self.survey.entry(path);
		let way = self.survey.way(path);
		let is_written = self.is_written(&entry.end, access) || self.is_written(&way.end, access);
		if is_written && access == Access::Absent {
			return self.add_own_answer(path, &entry);
		}
		if is_written || self.is_shared_with_a_written_file(&way.end, access) {
			self.refuse_hidden_change(path)?;
		}
		let is_absent = access == Access::Absent;
		if !self.is_left_out(&entry.end, access) && (is_absent || !entry.is_guessed) {
			drop(self.add(path, access)?);
		}
		if !is_absent || !entry.is_guessed {
			drop(self.add(&entry.end, access)?);
		}
		if way.end != entry.end {
			let is_there = fs::symlink_metadata(&way.end).is_ok();
			drop(self.add(&way.end, if is_there { access } else { Access::Absent })?);
		}
		self.add_link_list(&way)
	}

	fn fingerprint(
		&mut self,
		name: &UsedName,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<Fingerprint> {
		let fingerprint = self.survey.fingerprint(name, access, own_set)?;
		let is_found_elsewhere = name.kind == NameKind::Program && access == Access::Absent;
		if fingerprint.answers() || is_found_elsewhere || self.own_answer_set.contains(name) {
			Ok(fingerprint)
		} else if access == Access::Absent {
			Ok(Fingerprint::new(access, State::Absent))
		} else {
			Err(unusable_input(&name.path, &fingerprint.state))
		}
	}

	fn input_map(
		&mut self,
		own_set: &BTreeSet<PathBuf>,
	) -> io::Result<BTreeMap<UsedName, Fingerprint>> {
		let mut input_map = BTreeMap::new();
		while let Some((name, used)) = self.next_map.pop_first() {
			let fingerprint = if used.is_way {
				self.survey.link(&name)
			} else {
				self.fingerprint(&name, used.access, own_set)?
			};
			if fingerprint.is_program_text()
				&& let Some(program) = self.interpreter(&name)?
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
			drop(input_map.insert(name, fingerprint));
		}
		Ok(without_the_inside_of_nothing(input_map))
	}

	fn interpreter(&self, name: &UsedName) -> io::Result<Option<PathBuf>> {
		self.survey.absolute(name).map_or(Ok(None), |absolute| {
			interpreter(&absolute).map_err(|error| named_error(&absolute, &error))
		})
	}

	fn is_input(&self, name: &UsedName) -> bool {
		self.use_map
			.get(name)
			.is_some_and(|used| used.access != Access::Absent)
	}

	fn is_left_out(&mut self, absolute: &Path, access: Access) -> bool {
		let role = self.survey.role(absolute, access);
		role == Role::Never
			|| (matches!(role, Role::OwnWriteNever(_)) && self.is_own_state(absolute, access))
	}

	fn is_own_state(&mut self, absolute: &Path, access: Access) -> bool {
		let real = self.survey.entry(absolute).end;
		let is_changed_listing = access == Access::List
			&& self
				.written_set
				.iter()
				.any(|written| written.parent() == Some(&real));
		is_changed_listing || self.written_set.contains(&real)
	}

	fn is_shared_with_a_written_file(&mut self, real: &Path, access: Access) -> bool {
		!self.shared_set.is_empty()
			&& Inode::of_shared_file(real).is_some_and(|inode| self.shared_set.contains(&inode))
			&& !self.is_left_out(real, access)
	}

	fn is_written(&mut self, real: &Path, access: Access) -> bool {
		self.written_set.contains(real) && !self.is_left_out(real, access)
	}

	fn listed_set(&mut self) -> BTreeSet<PathBuf> {
		let trace = self.trace;
		let own_folder_list = self
			.own_answer_set
			.iter()
			.filter_map(|name| self.survey.absolute(name));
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
			next_map: BTreeMap::new(),
			own_answer_set: BTreeSet::new(),
			shared_set: shared_set(&written_set),
			survey,
			trace,
			use_map: BTreeMap::new(),
			written_set,
		}
	}

	fn own_entry(&mut self, created: &Path, listed_set: &BTreeSet<PathBuf>) -> Option<PathBuf> {
		let real = self.survey.entry(created).end;
		let stored = self.survey.root().name(&real);
		let is_own = listed_set.contains(real.parent()?)
			&& fs::symlink_metadata(&real).is_ok()
			&& !self.is_input(&UsedName::of_path(stored.clone()))
			&& self.survey.role(&real, Access::Stat) != Role::Never;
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

	pub(crate) fn recorded(mut self) -> io::Result<(RecordedPart, RecordedPart)> {
		let trace = self.trace;
		for (path, access) in &trace.access_map {
			self.add_use(path, *access)?;
		}
		let own_set = self.own_set();
		let input_map = self.input_map(&own_set)?;
		let (tree_map, environment_map) = input_map
			.into_iter()
			.partition(|(name, _)| self.use_map.get(name).is_some_and(|used| used.is_tree));
		Ok((
			RecordedPart::of(tree_map, &own_set, &mut self.survey),
			RecordedPart::of(environment_map, &own_set, &mut self.survey),
		))
	}

	fn refuse_hidden_change(&self, path: &Path) -> io::Result<()> {
		if self.trace.written_set.contains(path) {
			return Ok(());
		}
		Err(changed_under_another_name(path))
	}
}
