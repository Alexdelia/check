use std::time::Duration;

use finding::Finding;
use once::{Key, KeyEncoder};

const VERSION: u32 = 1;

pub(crate) fn any_left_out() -> Key {
	KeyEncoder::new("any left out", VERSION).key()
}

pub(crate) fn dated_pass(unit: &Key, limit: Duration) -> Key {
	let mut encoder = KeyEncoder::new("dated pass", VERSION);
	encoder.push_key(unit);
	encoder.push_text(&format!("{limit:?}"));
	encoder.key()
}

pub(crate) fn dated_step(generation: &Key, number: i128) -> Key {
	let mut encoder = KeyEncoder::new("dated step", VERSION);
	encoder.push_key(generation);
	encoder.push_text(&number.to_string());
	encoder.key()
}

fn derived(domain: &str, unit: &Key) -> Key {
	let mut encoder = KeyEncoder::new(domain, VERSION);
	encoder.push_key(unit);
	encoder.key()
}

pub(crate) fn failure(unit: &Key) -> Key {
	derived("failure", unit)
}

pub(crate) fn group(unit_list: &[Key]) -> Key {
	let mut encoder = KeyEncoder::new("failed group", VERSION);
	for unit in unit_list {
		encoder.push_key(unit);
	}
	encoder.key()
}

pub(crate) fn left_out(unit: &Key) -> Key {
	derived("left out", unit)
}

pub(crate) fn next_pass(pass: &Key) -> Key {
	derived("next pass", pass)
}

pub(crate) fn outside_record(work: &Key) -> Key {
	derived("outside record", work)
}

pub(crate) fn revocation(pass: &Key) -> Key {
	derived("revocation", pass)
}

pub(crate) fn shared_end(flight: &Key) -> Key {
	derived("shared end", flight)
}

pub(crate) fn tried_repair(identity: &Key, finding_list: &[Finding]) -> Key {
	let mut text_list: Vec<String> = finding_list
		.iter()
		.map(|finding| {
			format!(
				"{place} {code} {message}",
				code = finding.code.as_deref().unwrap_or_default(),
				message = finding.message,
				place = finding.place()
			)
		})
		.collect();
	text_list.sort_unstable();
	let mut encoder = KeyEncoder::new("tried repair", VERSION);
	encoder.push_key(identity);
	for text in &text_list {
		encoder.push_text(text);
	}
	encoder.key()
}
