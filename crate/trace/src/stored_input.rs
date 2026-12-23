use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Access;
use crate::recorded_input::RecordedInput;
use crate::state::{Fingerprint, State};
use crate::stored_path::{StoredPath, folder_and_name, path_of};

const NOT_AN_INPUT: &str = "a link must be an input";
const NOT_A_PATH: &str = "a raw byte of a path must be 2 hex digits";

type PathMap<Value> = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredInput {
	input: BTreeMap<Access, PathMap<State>>,
	link: PathMap<StoredPath>,
	own: BTreeMap<String, BTreeSet<String>>,
}

impl From<RecordedInput> for StoredInput {
	fn from(recorded: RecordedInput) -> Self {
		let (input_map, own_set) = recorded.into_part();
		let mut stored = Self::default();
		for (path, fingerprint) in input_map {
			if let Some(text) = fingerprint.link {
				insert(&mut stored.link, &path, StoredPath(text));
			}
			let path_map = stored.input.entry(fingerprint.access).or_default();
			insert(path_map, &path, fingerprint.state);
		}
		for path in own_set {
			let (folder, name) = folder_and_name(&path);
			let _: bool = stored.own.entry(folder).or_default().insert(name);
		}
		stored
	}
}

impl TryFrom<StoredInput> for RecordedInput {
	type Error = &'static str;

	fn try_from(stored: StoredInput) -> Result<Self, Self::Error> {
		let mut input_map = BTreeMap::new();
		for (access, path_map) in stored.input {
			for (path, state) in entry_list(path_map)? {
				drop(input_map.insert(path, Fingerprint::new(access, state)));
			}
		}
		for (path, text) in entry_list(stored.link)? {
			input_map.get_mut(&path).ok_or(NOT_AN_INPUT)?.link = Some(text.0);
		}
		let own_set = stored
			.own
			.iter()
			.flat_map(|(folder, name_set)| name_set.iter().map(|name| whole(folder, name)))
			.collect::<Result<_, _>>()?;
		Ok(Self::of_part(input_map, own_set))
	}
}

fn entry_list<Value>(path_map: PathMap<Value>) -> Result<Vec<(PathBuf, Value)>, &'static str> {
	path_map
		.into_iter()
		.flat_map(|(folder, name_map)| {
			name_map
				.into_iter()
				.map(move |(name, value)| whole(&folder, &name).map(|path| (path, value)))
		})
		.collect()
}

fn insert<Value>(path_map: &mut PathMap<Value>, path: &Path, value: Value) {
	let (folder, name) = folder_and_name(path);
	drop(path_map.entry(folder).or_default().insert(name, value));
}

fn whole(folder: &str, name: &str) -> Result<PathBuf, &'static str> {
	path_of(&[folder, name].concat()).ok_or(NOT_A_PATH)
}
