use std::collections::BTreeMap;

use crate::byte_path::{joined, normal};
use crate::never_input::is_never_input;
use crate::own_link::{LinkWay, OwnLinkMap};
use crate::path_use::Moment;
use crate::real_folder::RealFolderSet;
use crate::trace_text::Trace;
use crate::use_map::UseMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Landing {
	Exchange,
	Fresh,
	Replace,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PathLog {
	alias_map: BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, u64>>,
	own_link_map: OwnLinkMap,
	real_folder_set: RealFolderSet,
	use_map: UseMap,
}

impl PathLog {
	pub(crate) fn appear(&mut self, path: Vec<u8>, line: u64) {
		let name = self.name(path);
		self.real_folder_set.forget(&name);
		self.arrive(name, line);
	}

	fn arrive(&mut self, path: Vec<u8>, line: u64) {
		self.note(path.clone(), Moment::Absent, false, line);
		self.note(path, Moment::Write, false, line);
	}

	pub(crate) fn bind(&mut self, path: Vec<u8>, line: u64) {
		let name = self.link_way(path, true).end;
		self.arrive(name, line);
	}

	pub(crate) fn has_own_link(&self) -> bool {
		!self.own_link_map.is_empty()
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

	pub(crate) fn link_way(&self, path: Vec<u8>, follows: bool) -> LinkWay {
		self.own_link_map.way(self.name(path), follows)
	}

	pub(crate) fn merge(&mut self, other: Self) {
		for (real, name_map) in other.alias_map {
			let known_map = self.alias_map.entry(real).or_default();
			for (name, line) in name_map {
				let first = known_map.entry(name).or_insert(line);
				*first = line.min(*first);
			}
		}
		self.real_folder_set.merge(other.real_folder_set);
		self.use_map.merge(other.use_map);
	}

	pub(crate) fn name(&self, path: Vec<u8>) -> Vec<u8> {
		self.real_folder_set.reduced(normal(path))
	}

	pub(crate) fn note(&mut self, path: Vec<u8>, moment: Moment, follows: bool, line: u64) {
		let name = self.link_way(path, follows).end;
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
		self.use_map.own_child_list(&self.place(folder.to_vec()))
	}

	fn place(&self, path: Vec<u8>) -> Vec<u8> {
		self.link_way(path, false).end
	}

	pub(crate) fn remove(&mut self, path: Vec<u8>, line: u64) {
		let name = self.place(path);
		self.own_link_map.forget(&name);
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
		let from = self.place(source);
		let to = self.place(target);
		for child in child_list {
			self.arrive(joined(&to, child), line);
		}
		self.own_link_map.rename(&from, &to, landing);
		self.real_folder_set.forget(&from);
		self.real_folder_set.forget(&to);
		self.leave(from, line);
		match landing {
			Landing::Exchange => self.leave(to, line),
			Landing::Fresh => self.arrive(to, line),
			Landing::Replace => self.note(to, Moment::Write, false, line),
		}
	}

	pub(crate) fn symlink(&mut self, path: Vec<u8>, target: Vec<u8>, line: u64) {
		let name = self.place(path);
		self.own_link_map.add(name.clone(), target);
		self.appear(name, line);
	}
}
