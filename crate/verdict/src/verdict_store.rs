use std::io;
use std::time::Duration;

use jiff::Timestamp;
use once::{Key, Store};

use crate::{CheckMemory, RunRecord, SharedEnd, unit_key};

const KEPT_RUN: usize = 1;

#[derive(Clone, Debug)]
pub struct VerdictStore {
	store: Store,
}

impl VerdictStore {
	pub fn end_since(
		&self,
		flight: &Key,
		since: Timestamp,
		now: Timestamp,
	) -> io::Result<Option<SharedEnd>> {
		let found = self.store.value(&unit_key::shared_end(flight), now)?;
		Ok(found
			.and_then(|byte_list| serde_json::from_slice(&byte_list).ok())
			.filter(|end: &SharedEnd| end.ended >= since))
	}

	pub fn keep_end(&self, flight: &Key, end: &SharedEnd) -> io::Result<()> {
		let byte_list = serde_json::to_vec(end)?;
		self.store
			.put_value(&unit_key::shared_end(flight), &byte_list)
	}

	pub fn keep_run(&self, work: &Key, record: &RunRecord, now: Timestamp) -> io::Result<()> {
		let byte_list = serde_json::to_vec(record)?;
		self.store.push_record(work, &byte_list, KEPT_RUN, now)
	}

	pub fn last_run(&self, work: &Key) -> io::Result<Option<RunRecord>> {
		let record_list = self.store.record_list(work)?;
		Ok(record_list
			.last()
			.and_then(|byte_list| serde_json::from_slice(byte_list).ok()))
	}

	pub fn memory(&self, identity: &Key, limit: Option<Duration>) -> io::Result<CheckMemory> {
		self.store
			.ledger(identity)
			.map(|ledger| CheckMemory::new(ledger, limit, self.store.clone()))
	}

	#[must_use]
	pub const fn new(store: Store) -> Self {
		Self { store }
	}

	#[must_use]
	pub const fn store(&self) -> &Store {
		&self.store
	}
}
