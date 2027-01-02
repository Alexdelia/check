use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

use crate::Access;
use crate::byte_path::{SEPARATOR, has_parent_step, is_absolute, parent, path_buf};
use crate::path_use::{Moment, NEVER, PathUse};
use crate::real_folder::RealFolderSet;
use crate::repository::is_repository_state;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

#[derive(Clone, Debug, Default)]
pub(crate) struct UseMap {
	other_name_set: BTreeSet<Vec<u8>>,
	used: BTreeMap<Vec<u8>, PathUse>,
}

impl UseMap {
	fn folder_listed_since(&self, name: &[u8]) -> u64 {
		self.used
			.get(folder_of(name))
			.map_or(NEVER, PathUse::listed_since)
	}

	fn folder_new_since(&self, name: &[u8], first_use: u64) -> Option<u64> {
		if has_parent_step(name) {
			return None;
		}
		let mut folder = parent(name);
		while !folder.is_empty() {
			let new_since = self.used.get(folder).map_or(NEVER, PathUse::new_since);
			if new_since < first_use {
				return Some(new_since);
			}
			folder = parent(folder);
		}
		None
	}

	pub(crate) fn into_trace(self) -> Trace {
		let mut trace = Trace::default();
		for (name, path_use) in &self.used {
			self.judge(name, &self.whole_use(name, *path_use), &mut trace);
		}
		trace
	}

	fn judge(&self, name: &[u8], path_use: &PathUse, trace: &mut Trace) {
		let path = path_buf(name.to_vec());
		let listed_since = self.folder_listed_since(name);
		let other_name = self.other_name_set.contains(name);
		let access = path_use
			.access()
			.or_else(|| other_name.then_some(Access::Absent));
		let is_written = path_use.is_written();
		let is_new = path_use.new_since() != NEVER;
		let is_own_answer = is_written && access == Some(Access::Absent);
		if !is_own_answer && access.is_some_and(|used| is_repository_state(&path, used)) {
			trace.unseen_list.push(Unseen::Repository(path.clone()));
		}
		if path_use.is_modified_input() {
			let _: bool = trace.modified_set.insert(path.clone());
		}
		let is_made_before_the_listing =
			listed_since != NEVER && path_use.was_changed_before(listed_since);
		if is_written && (is_new || is_made_before_the_listing) {
			let _: bool = trace.created_set.insert(path.clone());
		}
		if path_use.is_own() {
			let _: bool = trace.replaced_set.insert(path.clone());
		}
		if is_written {
			let _: bool = trace.written_set.insert(path.clone());
		}
		if let Some(used) = access {
			let _: Option<Access> = trace.access_map.insert(path, used);
		}
	}

	pub(crate) fn merge(&mut self, other: Self) {
		self.other_name_set.extend(other.other_name_set);
		for (name, path_use) in other.used {
			self.used.entry(name).or_default().merge(&path_use);
		}
	}

	pub(crate) fn note(&mut self, name: Vec<u8>, moment: Moment, line: u64) {
		match self.used.get_mut(&name) {
			Some(path_use) => path_use.note(moment, line),
			None => self.used.entry(name).or_default().note(moment, line),
		}
	}

	pub(crate) fn own_child_list(&self, folder: &[u8]) -> Vec<Vec<u8>> {
		let start = [folder, b"/"].concat();
		self.used
			.range::<[u8], _>((Bound::Included(start.as_slice()), Bound::Unbounded))
			.take_while(|entry| entry.0.starts_with(&start))
			.filter(|entry| entry.1.is_written())
			.filter_map(|entry| entry.0.strip_prefix(start.as_slice()))
			.map(<[u8]>::to_vec)
			.collect()
	}

	pub(crate) fn reduce(&mut self, real_folder_set: &RealFolderSet) {
		let long_map = self
			.used
			.extract_if(.., |name, _| has_parent_step(name))
			.collect::<Vec<_>>();
		for (name, path_use) in long_map {
			self.used
				.entry(real_folder_set.reduced(name))
				.or_default()
				.merge(&path_use);
		}
	}

	pub(crate) fn share(&mut self, path: &[u8], name: &[u8], line: u64) {
		let Some(shared) = self.used.get(path).copied() else {
			return;
		};
		let Some(path_use) = self.used.get_mut(name) else {
			return;
		};
		path_use.merge_change(&shared);
		let _: bool = self.other_name_set.insert(name.to_vec());
		if shared.listed_since() != NEVER {
			path_use.note(Moment::List, line);
		}
	}

	fn whole_use(&self, name: &[u8], path_use: PathUse) -> PathUse {
		self.folder_new_since(name, path_use.first_moment())
			.map_or(path_use, |moment| path_use.absent_since(moment))
	}
}

fn folder_of(name: &[u8]) -> &[u8] {
	let folder = parent(name);
	if folder.is_empty() && is_absolute(name) {
		&[SEPARATOR]
	} else {
		folder
	}
}
