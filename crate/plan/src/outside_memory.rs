use std::io;

use jiff::Timestamp;
use once::Key;
use verdict::{JudgedChange, OutsideInput, OutsideRecord, VerdictStore};
use workspace::Workspace;

use crate::Scope;
use crate::path_text::path_text;
use crate::unread_store::UnreadStore;

#[derive(Clone, Debug)]
pub struct OutsideMemory {
	after_pass: OutsideRecord,
	at_start: OutsideRecord,
	known: OutsideRecord,
	place: Key,
}

impl OutsideMemory {
	pub fn begin(&self, store: &VerdictStore, now: Timestamp) -> io::Result<()> {
		if self.at_start == self.known {
			return Ok(());
		}
		store.keep_outside_record(&self.place, &self.at_start, now)
	}

	pub(crate) fn is_gone(
		&self,
		current: &OutsideInput,
		change: Option<&JudgedChange>,
		is_disk: bool,
	) -> bool {
		self.known.is_lost(current, change, is_disk)
	}

	pub(crate) fn read(store: Option<&VerdictStore>, place: Key) -> io::Result<Self> {
		let known = store
			.map(|found| {
				found
					.outside_record(&place)
					.map_err(|error| UnreadStore::error(found, error))
			})
			.transpose()?
			.unwrap_or_default();
		Ok(Self {
			after_pass: known.clone(),
			at_start: known.clone(),
			known,
			place,
		})
	}

	pub(crate) fn renewed(&self, current: &OutsideInput, is_same_tree: bool) -> Self {
		let at_start = self.at_start.clone().with(current);
		let after_pass = if is_same_tree && current.is_empty() {
			self.after_pass.clone()
		} else {
			at_start.clone()
		};
		Self {
			after_pass,
			at_start,
			known: self.known.clone(),
			place: self.place,
		}
	}

	pub fn settle(&self, store: &VerdictStore, now: Timestamp) -> io::Result<()> {
		if self.after_pass == self.at_start {
			return Ok(());
		}
		store.keep_outside_record(&self.place, &self.after_pass, now)
	}

	pub(crate) fn with(
		self,
		current: &OutsideInput,
		whole_change: Option<&JudgedChange>,
		is_disk: bool,
	) -> Self {
		let at_start = self.known.clone().with(current);
		let after_pass = match whole_change {
			Some(change) if current.is_empty() => at_start.clone().passed(change, is_disk),
			Some(_) | None => at_start.clone(),
		};
		Self {
			after_pass,
			at_start,
			..self
		}
	}
}

pub(crate) fn judged_change(workspace: &Workspace, scope: &Scope) -> Option<JudgedChange> {
	workspace.base.as_ref().map(|base| JudgedChange {
		base: base.commit.to_string(),
		touched_set: scope
			.touched_set
			.iter()
			.map(|path| path_text(path))
			.collect(),
	})
}
