use once::{Key, KeyEncoder};

const VERSION: u32 = 1;

pub(crate) fn dated_pass(unit: &Key) -> Key {
	derived("dated pass", unit)
}

fn derived(domain: &str, unit: &Key) -> Key {
	let mut encoder = KeyEncoder::new(domain, VERSION);
	encoder.push_key(unit);
	encoder.key()
}

pub(crate) fn failure(unit: &Key) -> Key {
	derived("failure", unit)
}

pub(crate) fn next_pass(pass: &Key) -> Key {
	derived("next pass", pass)
}

pub(crate) fn revocation(pass: &Key) -> Key {
	derived("revocation", pass)
}

pub(crate) fn shared_end(flight: &Key) -> Key {
	derived("shared end", flight)
}
