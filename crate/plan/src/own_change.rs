use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use setting::Check;
use verdict::VerdictStore;

use crate::part_draft::FORMAT_VERSION;
use crate::unread_store::UnreadStore;

const DOMAIN: &str = "own change";

pub(crate) fn own_change_key(work: &Key, check: &Check) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	encoder.push_key(work);
	encoder.push_text(&check.judged_definition());
	encoder.key()
}

pub(crate) fn own_change_set(
	store: Option<&VerdictStore>,
	work: &Key,
	check: &Check,
	now: Timestamp,
) -> io::Result<BTreeSet<PathBuf>> {
	store.map_or_else(
		|| Ok(BTreeSet::new()),
		|known| {
			known
				.path_set(&own_change_key(work, check), now)
				.map(Option::unwrap_or_default)
				.map_err(|error| UnreadStore::error(known, error))
		},
	)
}
