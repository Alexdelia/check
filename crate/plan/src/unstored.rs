use std::io;

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use verdict::VerdictStore;

use crate::part_draft::FORMAT_VERSION;

const DOMAIN: &str = "check unstored";

pub(crate) fn keep_unstored(
	store: &VerdictStore,
	identity: &Key,
	cause: &str,
	now: Timestamp,
) -> io::Result<()> {
	let known = unstored(store, identity)?.unwrap_or_default();
	if known == cause {
		return Ok(());
	}
	store
		.store()
		.push_record(&key(identity), cause.as_bytes(), 1, now)
}

pub(crate) fn unstored(store: &VerdictStore, identity: &Key) -> io::Result<Option<String>> {
	Ok(store
		.store()
		.record_list(&key(identity))?
		.pop()
		.and_then(|byte_list| String::from_utf8(byte_list).ok())
		.filter(|cause| !cause.is_empty()))
}

fn key(identity: &Key) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	encoder.push_key(identity);
	encoder.key()
}
