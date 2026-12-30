use once::{Key, KeyEncoder};
use setting::Check;

use crate::part_draft::FORMAT_VERSION;

const DOMAIN: &str = "own change";

pub(crate) fn own_change_key(work: &Key, check: &Check) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	encoder.push_key(work);
	encoder.push_text(&check.definition());
	encoder.key()
}
