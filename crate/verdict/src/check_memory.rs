use std::io;
use std::time::Duration;

use jiff::Timestamp;
use once::{Key, Ledger, Store};
use serde::de::DeserializeOwned;

use crate::{Failure, Recall, unit_key};

#[derive(Debug)]
pub struct CheckMemory {
	ledger: Ledger,
	limit: Option<Duration>,
	store: Store,
}

impl CheckMemory {
	fn current_pass(&self, unit: &Key) -> Key {
		let mut pass = *unit;
		while self.ledger.contains(&unit_key::revocation(&pass)) {
			pass = unit_key::next_pass(&pass);
		}
		pass
	}

	fn dated_recall(&self, unit: &Key, limit: Duration, now: Timestamp) -> io::Result<Recall> {
		let stored: Option<Timestamp> = self.stored(&unit_key::dated_pass(unit), now)?;
		Ok(stored.map_or(Recall::Unknown, |passed| {
			Duration::try_from(now.duration_since(passed))
				.ok()
				.filter(|age| *age <= limit)
				.map_or(Recall::Expired, |_| Recall::Passed)
		}))
	}

	pub(crate) fn group(&self, group: &Key, now: Timestamp) -> io::Result<Option<Vec<Key>>> {
		self.stored(group, now)
	}

	pub fn keep_failure(&mut self, unit: &Key, failure: &Failure) -> io::Result<()> {
		self.revoke(unit)?;
		if self.limit.is_some() || failure.is_of_the_machine() {
			return Ok(());
		}
		let byte_list = serde_json::to_vec(failure)?;
		self.store.put_value(&unit_key::failure(unit), &byte_list)
	}

	pub fn keep_group(&self, unit_list: &[Key]) -> io::Result<Key> {
		let group = unit_key::group(unit_list);
		self.store
			.put_value(&group, &serde_json::to_vec(unit_list)?)?;
		Ok(group)
	}

	pub fn keep_pass(&mut self, unit_list: &[Key], now: Timestamp) -> io::Result<()> {
		if self.limit.is_some() {
			let byte_list = serde_json::to_vec(&now)?;
			return unit_list.iter().try_for_each(|unit| {
				self.store
					.put_value(&unit_key::dated_pass(unit), &byte_list)
			});
		}
		for unit in unit_list {
			let _: bool = self.store.remove_value(&unit_key::failure(unit))?;
		}
		let pass_list: Vec<Key> = unit_list
			.iter()
			.map(|unit| self.current_pass(unit))
			.collect();
		self.ledger.add(&pass_list)
	}

	pub(crate) const fn new(ledger: Ledger, limit: Option<Duration>, store: Store) -> Self {
		Self {
			ledger,
			limit,
			store,
		}
	}

	pub fn recall(&self, unit: &Key, now: Timestamp) -> io::Result<Recall> {
		if let Some(limit) = self.limit {
			return self.dated_recall(unit, limit, now);
		}
		if self.ledger.contains(&self.current_pass(unit)) {
			return Ok(Recall::Passed);
		}
		let stored: Option<Failure> = self.stored(&unit_key::failure(unit), now)?;
		Ok(stored
			.filter(|failure| !failure.is_of_the_machine())
			.map_or(Recall::Unknown, Recall::Failed))
	}

	fn revocation_list(&self, unit: &Key) -> Vec<Key> {
		let mut revocation_list = Vec::new();
		let mut pass = self.current_pass(unit);
		while self.ledger.contains(&pass) {
			revocation_list.push(unit_key::revocation(&pass));
			pass = unit_key::next_pass(&pass);
		}
		revocation_list
	}

	pub fn revoke(&mut self, unit: &Key) -> io::Result<()> {
		if self.limit.is_some() {
			return self
				.store
				.remove_value(&unit_key::dated_pass(unit))
				.map(|_| ());
		}
		let _: bool = self.store.remove_value(&unit_key::failure(unit))?;
		self.ledger.add(&self.revocation_list(unit))
	}

	fn stored<T>(&self, key: &Key, now: Timestamp) -> io::Result<Option<T>>
	where
		T: DeserializeOwned,
	{
		let found = self.store.value(key, now)?;
		Ok(found.and_then(|byte_list| serde_json::from_slice(&byte_list).ok()))
	}
}
