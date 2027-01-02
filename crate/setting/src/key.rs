use crate::key_list::KEY_LIST;
use crate::subject::Subject;
use crate::value_kind::ValueKind;

#[derive(Clone, Copy, Debug)]
pub struct Key {
	pub goes: Option<&'static str>,
	pub name: &'static str,
	pub place: KeyPlace,
	pub text: &'static str,
	pub value: ValueKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyPlace {
	Check(&'static [Subject]),
	ExcludeGiven,
	Hook,
	Option(&'static [&'static str]),
	Package,
	Preset,
	Replacement,
	Root,
	Shell,
}

impl Key {
	pub(crate) const fn is_an_option(&self) -> bool {
		matches!(self.place, KeyPlace::Option(_))
	}

	pub(crate) fn is_of(&self, subject: Subject) -> bool {
		matches!(self.place, KeyPlace::Check(subject_list) if subject_list.contains(&subject))
	}

	pub(crate) const fn is_of_check(&self) -> bool {
		matches!(self.place, KeyPlace::Check(_))
	}

	pub(crate) fn is_option_of(&self, preset: &str) -> bool {
		matches!(self.place, KeyPlace::Option(preset_list) if preset_list.contains(&preset))
	}
}

pub(crate) fn check_key_list() -> Vec<&'static str> {
	name_list(Key::is_of_check)
}

pub(crate) fn gone(name: &str) -> &'static str {
	KEY_LIST
		.iter()
		.filter(|key| key.name == name)
		.find_map(|key| key.goes)
		.unwrap_or_default()
}

pub(crate) fn is_check_key(name: &str) -> bool {
	KEY_LIST
		.iter()
		.any(|key| key.name == name && key.is_of_check())
}

pub(crate) fn is_option(name: &str) -> bool {
	KEY_LIST
		.iter()
		.any(|key| key.name == name && key.is_an_option())
}

pub(crate) const fn key(
	name: &'static str,
	place: KeyPlace,
	value: ValueKind,
	text: &'static str,
) -> Key {
	Key {
		goes: None,
		name,
		place,
		text,
		value,
	}
}

pub(crate) fn option_list(preset: &str) -> Vec<&'static str> {
	name_list(|key| key.is_option_of(preset))
}

pub(crate) fn place_key_list(place: KeyPlace) -> Vec<&'static str> {
	name_list(|key| key.place == place)
}

pub(crate) fn takes(subject: Subject, name: &str) -> bool {
	KEY_LIST
		.iter()
		.any(|key| key.name == name && key.is_of(subject))
}

fn name_list(is_wanted: impl Fn(&Key) -> bool) -> Vec<&'static str> {
	KEY_LIST
		.iter()
		.filter(|key| is_wanted(key))
		.map(|key| key.name)
		.collect()
}
