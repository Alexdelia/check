use std::collections::BTreeMap;
use std::mem;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::known_content::KnownContent;

pub(crate) type KnownMap = BTreeMap<Vec<u8>, KnownContent>;

#[derive(Debug, Default)]
struct Learned {
	is_unwritten: bool,
	known_map: KnownMap,
}

#[derive(Debug, Default)]
pub(crate) struct LearnedContent(Mutex<Learned>);

impl LearnedContent {
	pub(crate) fn add(&self, name: &[u8], known: KnownContent) {
		let mut learned = self.learned();
		learned.is_unwritten = true;
		let _: Option<KnownContent> = learned.known_map.insert(name.to_vec(), known);
	}

	pub(crate) fn get(&self, name: &[u8]) -> Option<KnownContent> {
		self.learned().known_map.get(name).copied()
	}

	fn learned(&self) -> MutexGuard<'_, Learned> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn set_unwritten(&self) {
		self.learned().is_unwritten = true;
	}

	pub(crate) fn take_unwritten(&self) -> Option<KnownMap> {
		let mut learned = self.learned();
		mem::take(&mut learned.is_unwritten).then(|| learned.known_map.clone())
	}
}
