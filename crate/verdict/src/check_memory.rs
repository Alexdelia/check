use std::collections::BTreeSet;
use std::io;
use std::time::Duration;

use jiff::Timestamp;
use once::{Key, Ledger, Store};
use serde::de::DeserializeOwned;

use crate::verdict_store::stored_left_out;
use crate::{Failure, Recall, dated_pass, unit_key};

#[derive(Debug)]
pub struct CheckMemory {
	has_left_out: bool,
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

	fn dated_recall(&self, unit: &Key, limit: Duration, now: Timestamp) -> Recall {
		let generation = self.current_pass(&unit_key::dated_pass(unit, limit));
		if !self.ledger.contains(&generation) {
			return Recall::Unknown;
		}
		let is_young = dated_pass::young_step_list(&generation, limit, now)
			.iter()
			.any(|step| self.ledger.contains(step));
		if is_young {
			Recall::Passed
		} else {
			Recall::Expired
		}
	}

	pub(crate) fn group(&self, group: &Key, now: Timestamp) -> io::Result<Option<Vec<Key>>> {
		self.stored(group, now)
	}

	fn has_lost_left_out(&self, unit: &Key, now: Timestamp) -> io::Result<bool> {
		Ok(self.has_left_out
			&& self.ledger.contains(&unit_key::left_out(unit))
			&& stored_left_out(&self.store, unit, now)?.is_none())
	}

	fn keep_dated_pass(
		&mut self,
		unit_list: &[Key],
		limit: Duration,
		now: Timestamp,
	) -> io::Result<()> {
		let mut pass_list = Vec::new();
		for unit in unit_list {
			let generation = self.current_pass(&unit_key::dated_pass(unit, limit));
			pass_list.extend(dated_pass::step_now(&generation, limit, now));
			pass_list.push(generation);
		}
		self.ledger.add(&pass_list)
	}

	pub fn keep_failure(&mut self, unit: &Key, failure: &Failure) -> io::Result<()> {
		self.revoke(unit)?;
		if self.limit.is_some() || failure.is_of_the_machine() {
			return Ok(());
		}
		let byte_list = serde_json::to_vec(failure)?;
		let place = unit_key::failure(unit);
		self.store.put_value(&place, &byte_list)?;
		self.ledger.add(&[place])
	}

	pub fn keep_group(&self, unit_list: &[Key]) -> io::Result<Key> {
		let group = unit_key::group(unit_list);
		self.store
			.put_value(&group, &serde_json::to_vec(unit_list)?)?;
		Ok(group)
	}

	pub fn keep_left_out(
		&mut self,
		unit: &Key,
		finding_set: &BTreeSet<Key>,
		now: Timestamp,
	) -> io::Result<()> {
		let place = unit_key::left_out(unit);
		if finding_set.is_empty() && !self.ledger.contains(&place) {
			return Ok(());
		}
		if stored_left_out(&self.store, unit, now)?.as_ref() != Some(finding_set) {
			self.store
				.put_value(&place, &serde_json::to_vec(finding_set)?)?;
		}
		self.has_left_out = true;
		self.ledger.add(&[unit_key::any_left_out(), place])
	}

	pub fn keep_pass(&mut self, unit_list: &[Key], now: Timestamp) -> io::Result<()> {
		if let Some(limit) = self.limit {
			return self.keep_dated_pass(unit_list, limit, now);
		}
		for unit in unit_list {
			self.remove_failure(unit)?;
		}
		let pass_list: Vec<Key> = unit_list
			.iter()
			.map(|unit| self.current_pass(unit))
			.collect();
		self.ledger.add(&pass_list)
	}

	pub(crate) fn new(ledger: Ledger, limit: Option<Duration>, store: Store) -> Self {
		Self {
			has_left_out: ledger.contains(&unit_key::any_left_out()),
			ledger,
			limit,
			store,
		}
	}

	pub fn recall(&self, unit: &Key, now: Timestamp) -> io::Result<Recall> {
		let known = self.recall_verdict(unit, now)?;
		Ok(
			if known == Recall::Passed && self.has_lost_left_out(unit, now)? {
				Recall::Unknown
			} else {
				known
			},
		)
	}

	fn recall_verdict(&self, unit: &Key, now: Timestamp) -> io::Result<Recall> {
		if let Some(limit) = self.limit {
			return Ok(self.dated_recall(unit, limit, now));
		}
		if self.ledger.contains(&self.current_pass(unit)) {
			return Ok(Recall::Passed);
		}
		let place = unit_key::failure(unit);
		if !self.ledger.contains(&place) {
			return Ok(Recall::Unknown);
		}
		let stored: Option<Failure> = self.stored(&place, now)?;
		Ok(stored
			.filter(|failure| !failure.is_of_the_machine())
			.map_or(Recall::Unknown, Recall::Failed))
	}

	fn remove_failure(&self, unit: &Key) -> io::Result<()> {
		let place = unit_key::failure(unit);
		if self.ledger.contains(&place) {
			let _: bool = self.store.remove_value(&place)?;
		}
		Ok(())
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
		let _: bool = self.ledger.refresh()?;
		if let Some(limit) = self.limit {
			let pass = unit_key::dated_pass(unit, limit);
			return self.ledger.add(&self.revocation_list(&pass));
		}
		self.remove_failure(unit)?;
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
