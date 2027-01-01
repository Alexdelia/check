use std::io;

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use serde::{Deserialize, Serialize};
use verdict::VerdictStore;

use crate::ruling::Outcome;
use crate::trace_report::{Change, ChangeKind};

const DOMAIN: &str = "unwatchable";
const LONGEST_WAIT: u32 = 16;
const VERSION: u32 = 2;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct WatchMemory {
	pub is_doubted: bool,
	pub untraceable: Option<Untraceable>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Untraceable {
	pub cause: String,
	pub found_count: u32,
	pub skipped_count: u32,
}

impl Untraceable {
	const fn is_due(&self) -> bool {
		let doubled = 1_u32.checked_shl(self.found_count.saturating_sub(1));
		let wait = match doubled {
			Some(count) if count < LONGEST_WAIT => count,
			_ => LONGEST_WAIT,
		};
		self.skipped_count >= wait
	}
}

impl WatchMemory {
	fn blocked(self, cause: &str) -> Self {
		let found_count = self.untraceable.map_or(0, |known| known.found_count);
		Self {
			untraceable: Some(Untraceable {
				cause: cause.to_owned(),
				found_count: found_count.saturating_add(1),
				skipped_count: 0,
			}),
			..self
		}
	}

	pub(crate) fn keep(&self, store: &VerdictStore, identity: &Key) -> io::Result<()> {
		let byte_list = serde_json::to_vec(self)?;
		store.store().put_value(&key(identity), &byte_list)
	}

	pub(crate) fn learned(self, change: &Change, outcome: Outcome) -> Self {
		match change.kind {
			ChangeKind::ByChance => self,
			ChangeKind::Lasting | ChangeKind::TimeLimit => self.blocked(&change.cause),
			ChangeKind::Ring if change.is_confirmed_by(outcome) => Self::default(),
			ChangeKind::Ring if self.is_doubted => self.blocked(&change.cause),
			ChangeKind::Ring => Self {
				is_doubted: true,
				..self
			},
		}
	}

	pub(crate) fn obstacle(&self) -> Option<&str> {
		self.untraceable
			.as_ref()
			.filter(|known| !known.is_due())
			.map(|known| known.cause.as_str())
	}

	pub(crate) fn of(store: &VerdictStore, identity: &Key, now: Timestamp) -> io::Result<Self> {
		let found = store.store().value(&key(identity), now)?;
		Ok(found
			.and_then(|byte_list| serde_json::from_slice(&byte_list).ok())
			.unwrap_or_default())
	}

	pub(crate) const fn skipped(mut self) -> Self {
		if let Some(known) = &mut self.untraceable {
			known.skipped_count = known.skipped_count.saturating_add(1);
		}
		self
	}

	pub(crate) fn traced(self) -> Self {
		Self {
			untraceable: None,
			..self
		}
	}
}

fn key(identity: &Key) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_key(identity);
	encoder.key()
}
