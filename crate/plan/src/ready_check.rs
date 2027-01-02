use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use environment::CheckEnvironment;
use once::{Key, KeyEncoder};
use tree::ByteRule;
use verdict::{Failure, RunRecord, Subject};

use crate::part_draft::FORMAT_VERSION;
use crate::{OutsideMemory, OutwardInput, Reason};

const FLIGHT_DOMAIN: &str = "check flight";

#[derive(Clone, Debug)]
pub struct ReadyCheck {
	pub age_limit: Option<Duration>,
	pub binary_list: Vec<Key>,
	pub changed_source_list: Vec<PathBuf>,
	pub environment: CheckEnvironment,
	pub failed_list: Vec<StoredFailure>,
	pub held_map: BTreeMap<PathBuf, ByteRule>,
	pub identity: Key,
	pub ignored_list: Vec<PathBuf>,
	pub input_set: BTreeSet<PathBuf>,
	pub outside: OutsideMemory,
	pub outward: OutwardInput,
	pub passed_list: Vec<Key>,
	pub promise: Option<String>,
	pub reads_history: bool,
	pub reason: Option<Reason>,
	pub record: RunRecord,
	pub run_list: Vec<PlannedUnit>,
	pub shared_set: BTreeSet<PathBuf>,
	pub unkeyed: Option<PathBuf>,
	pub work: Key,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlannedUnit {
	pub key: Key,
	pub subject: Subject,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredFailure {
	pub failure: Failure,
	pub key: Key,
	pub subject: Subject,
}

impl ReadyCheck {
	#[must_use]
	pub fn flight(&self) -> Key {
		let mut key_list: Vec<Key> = self.run_list.iter().map(|unit| unit.key).collect();
		key_list.sort_unstable();
		let mut encoder = KeyEncoder::new(FLIGHT_DOMAIN, FORMAT_VERSION);
		encoder.push_key(&self.identity);
		for key in &key_list {
			encoder.push_key(key);
		}
		encoder.key()
	}

	#[must_use]
	pub const fn unit_count(&self) -> usize {
		self.failed_list
			.len()
			.saturating_add(self.passed_list.len())
			.saturating_add(self.run_list.len())
	}
}
