use std::collections::BTreeMap;

use environment::CheckEnvironment;
use once::{Key, KeyEncoder};
use setting::Check;

const DOMAIN: &str = "check named file";
const DOMAIN_VERSION: u32 = 1;

pub(crate) fn promise_text(
	check: &Check,
	environment: &CheckEnvironment,
	named_map: &BTreeMap<String, String>,
	unit: Option<&Key>,
) -> Option<String> {
	let mut encoder = KeyEncoder::new(DOMAIN, DOMAIN_VERSION);
	for (name, text) in named_map {
		encoder.push_text(name);
		encoder.push_text(text);
	}
	let unseen = format!(
		"{text} {named}",
		named = encoder.key(),
		text = environment.unseen_text.as_ref()?
	);
	if check.counted.is_some() {
		return Some(unseen);
	}
	unit.map(|key| format!("{unseen} {key}"))
}
