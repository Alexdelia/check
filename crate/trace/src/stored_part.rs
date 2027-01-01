use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Access;
use crate::recorded_part::RecordedPart;
use crate::state::{Fingerprint, State};
use crate::stored_path::{StoredPath, folder_and_name, path_of};
use crate::used_name::{NameKind, UsedName};

const NOT_AN_INPUT: &str = "a link must be an input";
const NOT_A_PATH: &str = "a raw byte of a path must be 2 hex digits";

type PathMap<Value> = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredPart {
	input: BTreeMap<NameKind, BTreeMap<Access, PathMap<State>>>,
	link: BTreeMap<NameKind, PathMap<StoredPath>>,
	own: BTreeMap<String, BTreeSet<String>>,
	root: StoredPath,
}

impl From<RecordedPart> for StoredPart {
	fn from(part: RecordedPart) -> Self {
		let mut stored = Self {
			input: BTreeMap::new(),
			link: BTreeMap::new(),
			own: BTreeMap::new(),
			root: StoredPath(part.root),
		};
		for (name, fingerprint) in part.input_map {
			if let Some(text) = fingerprint.link {
				let link_map = stored.link.entry(name.kind).or_default();
				insert(link_map, &name.path, StoredPath(text));
			}
			let access_map = stored.input.entry(name.kind).or_default();
			let path_map = access_map.entry(fingerprint.access).or_default();
			insert(path_map, &name.path, fingerprint.state);
		}
		for path in part.own_set {
			let (folder, name) = folder_and_name(&path);
			let _: bool = stored.own.entry(folder).or_default().insert(name);
		}
		stored
	}
}

impl TryFrom<StoredPart> for RecordedPart {
	type Error = &'static str;

	fn try_from(stored: StoredPart) -> Result<Self, Self::Error> {
		let mut input_map = BTreeMap::new();
		for (kind, access_map) in stored.input {
			for (access, path_map) in access_map {
				for (path, state) in entry_list(path_map)? {
					let name = UsedName::new(kind, path);
					drop(input_map.insert(name, Fingerprint::new(access, state)));
				}
			}
		}
		for (kind, path_map) in stored.link {
			for (path, text) in entry_list(path_map)? {
				let name = UsedName::new(kind, path);
				input_map.get_mut(&name).ok_or(NOT_AN_INPUT)?.link = Some(text.0);
			}
		}
		let own_set = stored
			.own
			.iter()
			.flat_map(|(folder, name_set)| name_set.iter().map(|name| whole(folder, name)))
			.collect::<Result<_, _>>()?;
		Ok(Self {
			input_map,
			own_set,
			root: stored.root.0,
		})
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
