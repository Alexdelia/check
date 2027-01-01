use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::time::Duration;

use finding::Finding;
use jiff::Timestamp;
use once::{Key, Store};

use crate::{CheckMemory, OutsideRecord, RunRecord, SharedEnd, unit_key};

const KEPT_RUN: usize = 1;
const PATH_END: u8 = 0;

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

	pub fn is_repair_tried(
		&self,
		identity: &Key,
		finding_list: &[Finding],
		now: Timestamp,
	) -> io::Result<bool> {
		self.store
			.value(&unit_key::tried_repair(identity, finding_list), now)
			.map(|found| found.is_some())
	}

	pub fn keep_end(&self, flight: &Key, end: &SharedEnd) -> io::Result<()> {
		let byte_list = serde_json::to_vec(end)?;
		self.store
			.put_value(&unit_key::shared_end(flight), &byte_list)
	}

	pub fn keep_left_out(&self, unit: &Key, count: usize, now: Timestamp) -> io::Result<()> {
		if stored_count(&self.store, unit, now)? == count {
			return Ok(());
		}
		self.store
			.put_value(&unit_key::left_out(unit), count.to_string().as_bytes())
	}

	pub fn keep_outside_record(
		&self,
		work: &Key,
		record: &OutsideRecord,
		now: Timestamp,
	) -> io::Result<()> {
		let byte_list = serde_json::to_vec(record)?;
		self.store
			.push_record(&unit_key::outside_record(work), &byte_list, KEPT_RUN, now)
	}

	pub fn keep_path_set(&self, key: &Key, path_set: &BTreeSet<PathBuf>) -> io::Result<()> {
		let mut byte_list = Vec::new();
		for path in path_set {
			byte_list.extend_from_slice(path.as_os_str().as_bytes());
			byte_list.push(PATH_END);
		}
		self.store.put_value(key, &byte_list)
	}

	pub fn keep_run(&self, work: &Key, record: &RunRecord, now: Timestamp) -> io::Result<()> {
		let byte_list = serde_json::to_vec(record)?;
		self.store.push_record(work, &byte_list, KEPT_RUN, now)
	}

	pub fn keep_tried_repair(&self, identity: &Key, finding_list: &[Finding]) -> io::Result<()> {
		self.store
			.put_value(&unit_key::tried_repair(identity, finding_list), b"tried")
	}

	pub fn last_run(&self, work: &Key) -> io::Result<Option<RunRecord>> {
		let record_list = self.store.record_list(work)?;
		Ok(record_list
			.last()
			.and_then(|byte_list| serde_json::from_slice(byte_list).ok()))
	}

	pub fn left_out_count(&self, unit_list: &[Key], now: Timestamp) -> io::Result<usize> {
		unit_list.iter().try_fold(0_usize, |total, unit| {
			Ok(total.saturating_add(stored_count(&self.store, unit, now)?))
		})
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

	pub fn outside_record(&self, work: &Key) -> io::Result<OutsideRecord> {
		let record_list = self.store.record_list(&unit_key::outside_record(work))?;
		Ok(record_list
			.last()
			.and_then(|byte_list| serde_json::from_slice(byte_list).ok())
			.unwrap_or_default())
	}

	pub fn path_set(&self, key: &Key, now: Timestamp) -> io::Result<Option<BTreeSet<PathBuf>>> {
		let found = self.store.value(key, now)?;
		Ok(found.map(|byte_list| {
			byte_list
				.split_inclusive(|byte| *byte == PATH_END)
				.filter_map(|name| name.strip_suffix(&[PATH_END]))
				.map(|name| PathBuf::from(OsStr::from_bytes(name)))
				.collect()
		}))
	}

	#[must_use]
	pub const fn store(&self) -> &Store {
		&self.store
	}
}

fn stored_count(store: &Store, unit: &Key, now: Timestamp) -> io::Result<usize> {
	let found = store.value(&unit_key::left_out(unit), now)?;
	Ok(found
		.and_then(|byte_list| str::from_utf8(&byte_list).ok()?.parse().ok())
		.unwrap_or_default())
}
