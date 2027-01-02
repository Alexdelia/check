use std::collections::BTreeMap;

use crate::byte_path::{SEPARATOR, joined, normal, parent};
use crate::never_input::is_never_input;
use crate::path_use::Moment;
use crate::real_folder::RealFolderSet;
use crate::trace_text::Trace;
use crate::use_map::UseMap;
use crate::way::LONGEST_LINK_CHAIN;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Landing {
	Exchange,
	Fresh,
	Replace,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PathLog {
	alias_map: BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, u64>>,
	own_link_map: BTreeMap<Vec<u8>, Vec<u8>>,
	real_folder_set: RealFolderSet,
	use_map: UseMap,
}

impl PathLog {
	fn arrive(&mut self, path: Vec<u8>, line: u64) {
		self.note(path.clone(), Moment::Absent, false, line);
		self.note(path, Moment::Write, false, line);
	}

	pub(crate) fn bind(&mut self, path: Vec<u8>, line: u64) {
		let name = self.through_own_link(self.name(path), true);
		self.arrive(name, line);
	}

	pub(crate) fn into_trace(mut self) -> Trace {
		for (path, name_map) in &self.alias_map {
			for (name, line) in name_map {
				self.use_map.share(path, name, *line);
			}
		}
		self.use_map.reduce(&self.real_folder_set);
		self.use_map.into_trace()
	}

	pub(crate) fn know_folder(&mut self, folder: &[u8]) {
		self.real_folder_set.know(folder);
	}

	fn leave(&mut self, path: Vec<u8>, line: u64) {
		self.note(path.clone(), Moment::Exist, false, line);
		self.note(path, Moment::Write, false, line);
	}

	pub(crate) fn merge(&mut self, other: Self) {
		for (real, name_map) in other.alias_map {
			let known_map = self.alias_map.entry(real).or_default();
			for (name, line) in name_map {
				let first = known_map.entry(name).or_insert(line);
				*first = line.min(*first);
			}
		}
		for (name, target) in other.own_link_map {
			let _: &mut Vec<u8> = self.own_link_map.entry(name).or_insert(target);
		}
		self.real_folder_set.merge(other.real_folder_set);
		self.use_map.merge(other.use_map);
	}

	pub(crate) fn name(&self, path: Vec<u8>) -> Vec<u8> {
		self.real_folder_set.reduced(normal(path))
	}

	pub(crate) fn note(&mut self, path: Vec<u8>, moment: Moment, follows: bool, line: u64) {
		let name = self.through_own_link(self.name(path), follows);
		if !is_never_input(&name) {
			self.use_map.note(name, moment, line);
		}
	}

	pub(crate) fn open_as(&mut self, path: Vec<u8>, real: Vec<u8>, line: u64) {
		let name = self.name(path);
		if name == real || is_never_input(&real) || is_never_input(&name) {
			return;
		}
		let first = self
			.alias_map
			.entry(real)
			.or_default()
			.entry(name)
			.or_insert(line);
		*first = line.min(*first);
	}

	pub(crate) fn own_child_list(&self, folder: &[u8]) -> Vec<Vec<u8>> {
		self.use_map.own_child_list(&self.name(folder.to_vec()))
	}

	pub(crate) fn remove(&mut self, path: Vec<u8>, line: u64) {
		let name = self.name(path);
		drop(self.own_link_map.remove(&name));
		self.leave(name, line);
	}

	pub(crate) fn rename(
		&mut self,
		source: Vec<u8>,
		target: Vec<u8>,
		landing: Landing,
		line: u64,
		child_list: &[Vec<u8>],
	) {
		let from = self.name(source);
		let to = self.name(target);
		for child in child_list {
			self.arrive(joined(&to, child), line);
		}
		drop(self.own_link_map.remove(&to));
		self.real_folder_set.forget(&from);
		self.real_folder_set.forget(&to);
		if let Some(text) = self.own_link_map.remove(&from) {
			drop(self.own_link_map.insert(to.clone(), text));
		}
		self.leave(from, line);
		match landing {
			Landing::Exchange => self.leave(to, line),
			Landing::Fresh => self.arrive(to, line),
			Landing::Replace => self.note(to, Moment::Write, false, line),
		}
	}

	fn step_through_own_link(&self, path: &[u8], follows: bool) -> Option<Vec<u8>> {
		let end = follows.then_some(path.len());
		path.iter()
			.enumerate()
			.skip(1)
			.filter_map(|(at, byte)| (*byte == SEPARATOR).then_some(at))
			.chain(end)
			.find_map(|at| {
				let (link, rest) = path.split_at_checked(at)?;
				let target = joined(parent(link), self.own_link_map.get(link)?);
				Some(normal([target.as_slice(), rest].concat()))
			})
	}

	pub(crate) fn symlink(&mut self, path: Vec<u8>, target: Vec<u8>, line: u64) {
		let name = self.name(path);
		drop(self.own_link_map.insert(name.clone(), target));
		self.real_folder_set.forget(&name);
		self.arrive(name, line);
	}

	fn through_own_link(&self, path: Vec<u8>, follows: bool) -> Vec<u8> {
		if self.own_link_map.is_empty() {
			return path;
		}
		let mut current = path;
		for _ in 0..LONGEST_LINK_CHAIN {
			match self.step_through_own_link(&current, follows) {
				Some(next) => current = next,
				None => break,
			}
		}
		current
	}
}
