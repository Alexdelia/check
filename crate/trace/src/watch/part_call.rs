use std::collections::BTreeSet;
use std::sync::Arc;

use crate::first_use::FirstUse;
use crate::part_log::{CountWay, PartLog};
use crate::watch::finding::Finding;
use crate::watch::noted_call::{NotedCall, Start};
use crate::watch::process_state::Underway;

#[derive(Clone, Debug)]
pub(crate) struct PartCall {
	pub finding_list: Arc<[Finding]>,
	pub is_repeated: bool,
	pub line: u64,
	pub one: Underway,
	pub start: Option<Start>,
	pub way: CountWay,
}

impl From<&NotedCall> for PartCall {
	fn from(call: &NotedCall) -> Self {
		Self {
			finding_list: call.finding_list.as_slice().into(),
			is_repeated: false,
			line: call.line,
			one: call.one,
			start: call.start.clone(),
			way: call.way,
		}
	}
}

impl PartCall {
	pub(crate) fn begins_a_session(&self) -> bool {
		self.finding_list
			.iter()
			.any(|finding| matches!(finding, Finding::NewSession(_)))
	}

	pub(crate) fn count_listing(&mut self, known_set: &mut BTreeSet<i32>) {
		if !self.lists() {
			return;
		}
		for finding in Arc::make_mut(&mut self.finding_list) {
			if let Finding::Listed(listing) = finding {
				listing.is_begun |= known_set.insert(listing.descriptor);
			}
		}
	}

	pub(crate) fn join(&mut self, other: &Self) {
		self.finding_list = self
			.finding_list
			.iter()
			.chain(other.finding_list.iter())
			.cloned()
			.collect();
		self.is_repeated = false;
	}

	fn lists(&self) -> bool {
		self.finding_list
			.iter()
			.any(|finding| matches!(finding, Finding::Listed(_)))
	}

	pub(crate) fn write(&self, log: &mut PartLog) {
		for finding in self.finding_list.iter() {
			match finding {
				Finding::Counted(path) => log.count(path, self.way, 1),
				Finding::Done(action) => log.done(action.clone(), self.line, &[]),
				Finding::Folder(folder) => log.know_folder(folder),
				Finding::Listed(listing) => {
					if listing.is_begun {
						log.count(&listing.folder, self.way, 1);
					}
				}
				Finding::Listing(folder, found) => {
					log.first_listed(folder.clone(), *found, self.line);
				}
				Finding::Named(path, first) => log.first_used(path.clone(), *first, self.line),
				Finding::OtherView(name) => log.unseen(Finding::unseen_behind(name)),
				Finding::Seen(path, stamp) => {
					log.first_used(path.clone(), FirstUse::of_file(*stamp), self.line);
				}
				Finding::Socket { is_own, name } => log.name_socket(*is_own, name.clone()),
				Finding::Unseen(unseen) => log.unseen(unseen.clone()),
				Finding::Changed(_)
				| Finding::Document(_)
				| Finding::Doubt(_)
				| Finding::HandedOver(..)
				| Finding::NewSession(_) => {}
			}
		}
	}

	pub(crate) fn write_again(&self, log: &mut PartLog, is_doubted: bool) {
		self.write(log);
		if is_doubted {
			return;
		}
		for finding in self.finding_list.iter() {
			if let Finding::Doubt(doubt) = finding {
				for action in &doubt.done {
					log.done(action.clone(), self.line, &[]);
				}
			}
		}
	}

	pub(crate) fn writes_document_of(&self, process: u32) -> bool {
		let name = format!("{process}.json");
		self.finding_list.iter().any(
			|finding| matches!(finding, Finding::Document(known) if known.as_slice() == name.as_bytes()),
		)
	}
}
