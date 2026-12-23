use std::collections::BTreeMap;
use std::ops::Bound;

use crate::byte_path::{SEPARATOR, joined, normal, parent, path_buf};
use crate::never_input::is_never_input;
use crate::path_use::{Moment, PathUse};
use crate::trace_text::Trace;

const LONGEST_LINK_CHAIN: usize = 40;

#[derive(Debug, Default)]
pub(crate) struct PathLog {
	alias_map: BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, u64>>,
	own_link_map: BTreeMap<Vec<u8>, Vec<u8>>,
	used: BTreeMap<Vec<u8>, PathUse>,
}

impl PathLog {
	fn give_listing_to_every_name(&mut self) {
		for (path, name_map) in &self.alias_map {
			if self.used.get(path).is_some_and(PathUse::is_listed) {
				for (name, line) in name_map {
					self.used
						.entry(name.clone())
						.or_default()
						.note(Moment::List, *line);
				}
			}
		}
	}

	pub(crate) fn into_trace(mut self) -> Trace {
		self.give_listing_to_every_name();
		let mut trace = Trace::default();
		for (name, path_use) in self.used {
			let path = path_buf(name);
			if path_use.is_own() {
				let _: bool = trace.written_set.insert(path.clone());
			}
			if path_use.is_modified_input() {
				let _: bool = trace.modified_set.insert(path.clone());
			}
			if let Some(access) = path_use.access() {
				let _: Option<_> = trace.access_map.insert(path, access);
			}
		}
		trace
	}

	pub(crate) fn note(&mut self, path: Vec<u8>, moment: Moment, follows: bool, line: u64) {
		let name = self.through_own_link(normal(path), follows);
		if is_never_input(&name) {
			return;
		}
		match self.used.get_mut(&name) {
			Some(path_use) => path_use.note(moment, line),
			None => self.used.entry(name).or_default().note(moment, line),
		}
	}

	pub(crate) fn open_as(&mut self, name: Vec<u8>, path: Vec<u8>, line: u64) {
		let normal_name = normal(name);
		if normal_name == path || is_never_input(&path) || is_never_input(&normal_name) {
			return;
		}
		let first = self
			.alias_map
			.entry(path)
			.or_default()
			.entry(normal_name)
			.or_insert(line);
		*first = line.min(*first);
	}

	pub(crate) fn remove(&mut self, path: Vec<u8>, line: u64) {
		let name = normal(path);
		drop(self.own_link_map.remove(&name));
		self.note(name, Moment::Write, false, line);
	}

	pub(crate) fn rename(&mut self, source: Vec<u8>, target: Vec<u8>, line: u64) {
		let from = normal(source);
		let to = normal(target);
		self.rename_own_child(&from, &to, line);
		drop(self.own_link_map.remove(&to));
		if let Some(text) = self.own_link_map.remove(&from) {
			drop(self.own_link_map.insert(to.clone(), text));
		}
		self.note(from, Moment::Write, false, line);
		self.note(to, Moment::Write, false, line);
	}

	fn rename_own_child(&mut self, from: &[u8], to: &[u8], line: u64) {
		let folder = [from, b"/"].concat();
		let child_list: Vec<Vec<u8>> = self
			.used
			.range::<[u8], _>((Bound::Included(folder.as_slice()), Bound::Unbounded))
			.take_while(|entry| entry.0.starts_with(&folder))
			.filter(|entry| entry.1.is_own())
			.filter_map(|entry| entry.0.strip_prefix(folder.as_slice()))
			.map(|name| joined(to, name))
			.collect();
		for child in child_list {
			self.note(child, Moment::Write, false, line);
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
		let name = normal(path);
		drop(self.own_link_map.insert(name.clone(), target));
		self.note(name, Moment::Write, false, line);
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
