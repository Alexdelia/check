use std::collections::BTreeMap;
use std::ops::Bound;

use crate::Access;
use crate::byte_path::{SEPARATOR, has_parent_step, is_absolute, parent, path_buf};
use crate::path_use::{Moment, NEVER, PathUse};
use crate::real_folder::RealFolderSet;
use crate::repository::is_repository_state;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

#[derive(Debug, Default)]
pub(crate) struct UseMap {
	used: BTreeMap<Vec<u8>, PathUse>,
}

impl UseMap {
	fn access(&self, name: &[u8], path_use: &PathUse) -> Option<Access> {
		let access = path_use.access();
		if !matches!(access, None | Some(Access::Absent)) || !self.is_in_a_new_folder(name, path_use)
		{
			return access;
		}
		path_use.is_written().then_some(Access::Absent)
	}

	fn folder_listed_since(&self, name: &[u8]) -> u64 {
		self.used
			.get(folder_of(name))
			.map_or(NEVER, PathUse::listed_since)
	}

	pub(crate) fn into_trace(self) -> Trace {
		let mut trace = Trace::default();
		for (name, path_use) in &self.used {
			self.judge(name, path_use, &mut trace);
		}
		trace
	}

	fn is_in_a_new_folder(&self, name: &[u8], path_use: &PathUse) -> bool {
		if has_parent_step(name) {
			return false;
		}
		let first = path_use.first_moment();
		let mut folder = parent(name);
		while !folder.is_empty() {
			let is_new = self
				.used
				.get(folder)
				.is_some_and(|above| above.new_since() < first);
			if is_new {
				return true;
			}
			folder = parent(folder);
		}
		false
	}

	fn judge(&self, name: &[u8], path_use: &PathUse, trace: &mut Trace) {
		let path = path_buf(name.to_vec());
		let access = self.access(name, path_use);
		let listed_since = self.folder_listed_since(name);
		let is_written = path_use.is_written();
		let is_new = path_use.new_since() != NEVER || self.is_in_a_new_folder(name, path_use);
		let is_own_answer = is_written && access == Some(Access::Absent);
		if access.is_some() && !is_own_answer && is_repository_state(&path) {
			trace.unseen_list.push(Unseen::Repository(path.clone()));
		}
		if path_use.is_modified_input()
			|| (!is_new && path_use.may_have_appeared_after(listed_since))
		{
			let _: bool = trace.modified_set.insert(path.clone());
		}
		let is_made_before_the_listing =
			listed_since != NEVER && path_use.was_changed_before(listed_since);
		if is_written && (is_new || is_made_before_the_listing) {
			let _: bool = trace.created_set.insert(path.clone());
		}
		if is_written {
			let _: bool = trace.written_set.insert(path.clone());
		}
		if let Some(used) = access {
			let _: Option<Access> = trace.access_map.insert(path, used);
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
			.filter(|entry| entry.1.is_own())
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
		if shared.listed_since() != NEVER {
			path_use.note(Moment::List, line);
		}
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
