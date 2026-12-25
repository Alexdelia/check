use std::collections::BTreeMap;

use crate::SettingError;
use crate::entry::Entry;
use crate::place::Place;

const ENABLE_KEY: &str = "enable";
const ENV_KEY: &str = "env";
const ENV_TYPE: &str = "a table of strings";

#[derive(Clone, Debug)]
pub(crate) struct CheckTable<'text> {
	pub entry_map: BTreeMap<&'text str, Entry<'text>>,
	pub env_map: BTreeMap<&'text str, Entry<'text>>,
	pub listed: Option<Entry<'text>>,
	pub name: &'text str,
	pub place: Place<'text>,
}

impl<'text> CheckTable<'text> {
	fn enable_again(&mut self, listing: &Entry<'text>) {
		if self
			.entry_map
			.get(ENABLE_KEY)
			.is_some_and(|enable| enable.key_place.source.rank < listing.key_place.source.rank)
		{
			let _: Option<Entry<'_>> = self.entry_map.remove(ENABLE_KEY);
		}
	}

	pub(crate) fn from_entry(entry: &Entry<'text>) -> Result<Self, SettingError> {
		let entry_list = entry.table("a table of keys")?;
		let env_list = match entry_list.iter().find(|inner| inner.key == ENV_KEY) {
			Some(env) => env.table(ENV_TYPE)?,
			None => Vec::new(),
		};
		Ok(Self {
			entry_map: keyed(entry_list),
			env_map: keyed(env_list),
			listed: None,
			name: entry.key,
			place: entry.key_place,
		})
	}

	pub(crate) const fn from_list(
		element: Entry<'text>,
		name: &'text str,
		place: Place<'text>,
	) -> Self {
		Self {
			entry_map: BTreeMap::new(),
			env_map: BTreeMap::new(),
			listed: Some(element),
			name,
			place,
		}
	}

	pub(crate) fn merge(&mut self, later: Self) {
		if let Some(listing) = later.listed.as_ref() {
			self.enable_again(listing);
		}
		if !later.entry_map.is_empty() {
			self.place = later.place;
		}
		self.entry_map.extend(later.entry_map);
		self.env_map.extend(later.env_map);
		self.listed = later.listed.or(self.listed);
	}

	pub(crate) fn place_of(&self, key: &str) -> Place<'text> {
		self.entry_map.get(key).map_or(self.place, Entry::place)
	}

	pub(crate) fn read<T>(
		&self,
		key: &str,
		reader: impl Fn(&Entry<'text>) -> Result<T, SettingError>,
	) -> Result<Option<T>, SettingError> {
		self.entry_map.get(key).map(reader).transpose()
	}
}

fn keyed(entry_list: Vec<Entry<'_>>) -> BTreeMap<&str, Entry<'_>> {
	entry_list
		.into_iter()
		.map(|entry| (entry.key, entry))
		.collect()
}
