use std::io;

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use verdict::VerdictStore;

const DOMAIN: &str = "unwatchable";
const VERSION: u32 = 1;

pub(crate) fn forget_unwatchable(
	store: &VerdictStore,
	identity: &Key,
	now: Timestamp,
) -> io::Result<()> {
	if unwatchable(store, identity, now)?.is_some() {
		return keep_unwatchable(store, identity, "");
	}
	Ok(())
}

pub(crate) fn keep_unwatchable(
	store: &VerdictStore,
	identity: &Key,
	cause: &str,
) -> io::Result<()> {
	store.store().put_value(&key(identity), cause.as_bytes())
}

fn key(identity: &Key) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_key(identity);
	encoder.key()
}

pub(crate) fn unwatchable(
	store: &VerdictStore,
	identity: &Key,
	now: Timestamp,
) -> io::Result<Option<String>> {
	let found = store.store().value(&key(identity), now)?;
	Ok(found
		.map(|byte_list| String::from_utf8_lossy(&byte_list).into_owned())
		.filter(|cause| !cause.is_empty()))
}
