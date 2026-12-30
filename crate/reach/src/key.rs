use object::Digest;
use once::{Key, KeyEncoder};

pub(crate) const VERSION: u32 = 1;

pub(crate) fn key(domain: &str, digest: Digest) -> Key {
	let mut encoder = KeyEncoder::new(domain, VERSION);
	encoder.push_byte_list(&digest.to_byte_array());
	encoder.key()
}
