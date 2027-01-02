use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use once::Key;
use plan::{PlannedCheck, ReadyCheck};
use tree::WorktreeListing;
use verdict::{Judgment, Subject};

use crate::check_end::CheckEnd;
use crate::movement::Movement;
use crate::trace_report::Change;
use crate::workplace::PlaceKind;
use crate::writer::Writer;

pub(crate) const ATTEMPT_LIMIT: u32 = 3;
pub(crate) const FIRST: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaceWish {
	Free,
	Snapshot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TraceWish {
	Again,
	Never,
	Proof,
	Record,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UnheldFile {
	Copied,
	Missing,
}

#[derive(Clone, Debug)]
pub(crate) struct Attempt {
	pub change: Option<Change>,
	pub changed_set: BTreeSet<PathBuf>,
	pub has_failed: bool,
	pub is_alone: bool,
	pub is_renewed: bool,
	pub listed: Timestamp,
	pub listing: Option<Arc<WorktreeListing>>,
	pub log_head: String,
	pub number: u32,
	pub return_count: u32,
	pub settled_set: BTreeSet<Key>,
	pub stirred_set: BTreeSet<PathBuf>,
	pub trace: TraceWish,
	pub unheld: UnheldFile,
	pub wish: PlaceWish,
	pub writer: Writer,
	pub written_set: BTreeSet<PathBuf>,
}

#[derive(Debug)]
pub(crate) struct Again {
	pub attempt: Attempt,
	pub duration: Duration,
	pub planned: Arc<PlannedCheck>,
}

#[derive(Debug)]
pub(crate) enum AttemptEnd {
	Again(Box<Again>),
	Ended(Box<CheckEnd>),
}

impl Attempt {
	pub(crate) fn after(&self, kind: PlaceKind, movement: &Movement, writer: &Writer) -> Self {
		let number = self.number.saturating_add(1);
		Self {
			changed_set: self
				.changed_set
				.union(&movement.changed_set)
				.cloned()
				.collect(),
			is_alone: kind == PlaceKind::Snapshot || number >= ATTEMPT_LIMIT,
			is_renewed: false,
			number,
			stirred_set: self.stirred_with(movement),
			trace: match self.trace {
				TraceWish::Again | TraceWish::Never => self.trace,
				TraceWish::Proof | TraceWish::Record
					if kind != PlaceKind::Snapshot && self.needs_proof(movement, writer) =>
				{
					TraceWish::Proof
				}
				TraceWish::Proof | TraceWish::Record => TraceWish::Record,
			},
			writer: writer.clone(),
			written_set: self
				.written_set
				.iter()
				.chain(&movement.moved_set)
				.chain(&movement.written_set)
				.cloned()
				.collect(),
			..self.clone()
		}
	}

	pub(crate) fn first(listed: Timestamp) -> Self {
		Self {
			change: None,
			changed_set: BTreeSet::new(),
			has_failed: false,
			is_alone: false,
			is_renewed: false,
			listed,
			listing: None,
			log_head: String::new(),
			number: FIRST,
			return_count: 0,
			settled_set: BTreeSet::new(),
			stirred_set: BTreeSet::new(),
			trace: TraceWish::Record,
			unheld: UnheldFile::Missing,
			wish: PlaceWish::Free,
			writer: Writer::default(),
			written_set: BTreeSet::new(),
		}
	}

	pub(crate) fn in_snapshot(&self) -> Self {
		Self {
			change: self.change.clone(),
			has_failed: self.has_failed,
			log_head: self.log_head.clone(),
			return_count: self.return_count.saturating_add(1),
			settled_set: self.settled_set.clone(),
			stirred_set: self.stirred_set.clone(),
			trace: match self.trace {
				TraceWish::Again | TraceWish::Never => self.trace,
				TraceWish::Proof | TraceWish::Record => TraceWish::Record,
			},
			unheld: self.unheld,
			wish: PlaceWish::Snapshot,
			..Self::first(self.listed)
		}
	}

	pub(crate) const fn is_last(&self) -> bool {
		self.number >= ATTEMPT_LIMIT
	}

	fn needs_proof(&self, movement: &Movement, writer: &Writer) -> bool {
		let is_moved_again = !movement.moved_set.is_disjoint(&self.written_set);
		is_moved_again || !writer.unknown_set(&movement.touched_set).is_empty()
	}

	pub(crate) fn settled_by(mut self, ready: &ReadyCheck, judgment: &Judgment) -> Self {
		let subject_set: BTreeSet<&Subject> = judgment.subject_iter().collect();
		self.settled_set.extend(
			ready
				.run_list
				.iter()
				.filter(|unit| subject_set.contains(&unit.subject))
				.map(|unit| unit.key),
		);
		self
	}

	pub(crate) fn stirred_with(&self, movement: &Movement) -> BTreeSet<PathBuf> {
		self.stirred_set
			.union(&movement.stirred_set)
			.cloned()
			.collect()
	}

	pub(crate) fn unwatched(&self, change: Option<Change>) -> Self {
		Self {
			change,
			trace: TraceWish::Never,
			..self.clone()
		}
	}
}

impl AttemptEnd {
	pub(crate) fn ended(end: CheckEnd) -> Self {
		Self::Ended(Box::new(end))
	}
}
