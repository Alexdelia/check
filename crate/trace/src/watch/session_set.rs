use std::collections::BTreeMap;
use std::process;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use launcher::{KnownSession, ProcessRow};

use crate::watch::guard_post::GuardPost;

#[derive(Clone, Debug, Default)]
pub(crate) struct SessionSet {
	guard_post: Option<Arc<GuardPost>>,
	known: Arc<Mutex<BTreeMap<u32, KnownSession>>>,
}

impl SessionSet {
	pub(crate) fn add(&self, number: u32) {
		if let Some(session) = KnownSession::of(number) {
			self.keep(session);
		}
	}

	pub(crate) fn contains(&self, number: u32) -> bool {
		self.known().contains_key(&number)
	}

	pub(crate) fn guarded_by(guard_post: Arc<GuardPost>) -> Self {
		Self {
			guard_post: Some(guard_post),
			known: Arc::default(),
		}
	}

	pub(crate) fn is_known(&self) -> bool {
		!self.known().is_empty()
	}

	pub(crate) fn keep(&self, session: KnownSession) {
		let _: Option<KnownSession> = self.known().insert(session.number, session);
		if let Some(guard_post) = &self.guard_post {
			guard_post.tell_session(session);
		}
	}

	fn known(&self) -> MutexGuard<'_, BTreeMap<u32, KnownSession>> {
		self.known.lock().unwrap_or_else(PoisonError::into_inner)
	}

	pub(crate) fn list(&self) -> Vec<u32> {
		if self.known().is_empty() {
			return Vec::new();
		}
		self.list_among(process::id(), &ProcessRow::all())
	}

	pub(crate) fn list_among(&self, own: u32, row_list: &[ProcessRow]) -> Vec<u32> {
		let parent_map: BTreeMap<u32, u32> = row_list
			.iter()
			.map(|row| (row.number, row.parent))
			.collect();
		let mut known = self.known();
		known.retain(|_, session| !session.is_over(row_list));
		known
			.values()
			.filter(|session| {
				session
					.member_list(row_list)
					.iter()
					.any(|row| descends_from(own, row.number, &parent_map))
			})
			.map(|session| session.number)
			.collect()
	}
}

fn descends_from(own: u32, process: u32, parent_map: &BTreeMap<u32, u32>) -> bool {
	let mut current = process;
	for _ in 0..parent_map.len() {
		match parent_map.get(&current) {
			Some(parent) if *parent == own => return true,
			Some(parent) => current = *parent,
			None => return false,
		}
	}
	false
}
