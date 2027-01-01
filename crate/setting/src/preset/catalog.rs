use std::sync::{LazyLock, OnceLock};

use crate::Preset;
use crate::preset::preset_file::parsed;

static PRESET_LIST: LazyLock<Vec<Preset>> = LazyLock::new(|| {
	TEXT_LIST
		.iter()
		.filter_map(|&(name, _)| preset(name))
		.copied()
		.collect()
});
static PARSED_LIST: LazyLock<Vec<OnceLock<Option<Preset>>>> =
	LazyLock::new(|| TEXT_LIST.iter().map(|_| OnceLock::new()).collect());
pub(super) static TEXT_LIST: &[(&str, &str)] =
	include!(concat!(env!("OUT_DIR"), "/preset_text.rs"));

#[derive(Clone, Copy, Debug)]
pub(crate) struct Catalog {
	pub find: fn(&str) -> Option<&'static Preset>,
	pub name_list: fn() -> Vec<&'static str>,
}

impl Catalog {
	pub(crate) const OWN: Self = Self {
		find: preset,
		name_list: preset_name_list,
	};
}

#[must_use]
pub fn preset(name: &str) -> Option<&'static Preset> {
	let place = TEXT_LIST
		.binary_search_by_key(&name, |&(known, _)| known)
		.ok()?;
	let &(known, text) = TEXT_LIST.get(place)?;
	PARSED_LIST
		.get(place)?
		.get_or_init(|| parsed(known, text).ok())
		.as_ref()
}

#[must_use]
pub fn preset_list() -> &'static [Preset] {
	&PRESET_LIST
}

#[must_use]
pub fn preset_name_list() -> Vec<&'static str> {
	TEXT_LIST.iter().map(|&(name, _)| name).collect()
}
