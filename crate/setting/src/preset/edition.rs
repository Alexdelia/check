use toml::{Table, Value};

use crate::PresetInput;
use crate::manifest::{MANIFEST, holds_workspace, workspace};
use crate::preset::edition_group::EditionMap;
use crate::preset::nearest_config::NearestConfig;
use crate::preset::option_value::{choice, required};

const EDITION: &str = "edition";
const EDITION_LIST: &[&str] = &["2015", "2018", "2021", "2024"];
const EDITION_WITHOUT_KEY: &str = "2015";
pub(super) const RUSTFMT_CONFIG: &[&str] = &[".rustfmt.toml", "rustfmt.toml"];

pub(super) enum Declared {
	Edition(String),
	Inherited,
	Missing,
}

impl Declared {
	pub(super) fn inherited<'table>(
		mut parent_list: impl Iterator<Item = &'table Table>,
	) -> Option<String> {
		parent_list
			.find(|manifest| holds_workspace(manifest))
			.and_then(workspace_edition)
	}

	pub(super) fn read(manifest: &Table) -> Self {
		let Some(package) = manifest.get("package") else {
			return Self::Missing;
		};
		match package.get(EDITION) {
			None => Self::Edition(EDITION_WITHOUT_KEY.to_owned()),
			Some(Value::String(edition)) => Self::Edition(edition.clone()),
			Some(_) => Self::Inherited,
		}
	}
}

pub(super) fn default_edition(
	input: &PresetInput<'_>,
	edition_map: &EditionMap,
) -> Result<Option<String>, String> {
	let manifest_list = NearestConfig::list(input, &[MANIFEST]).collect::<Vec<_>>();
	let Some(nearest) = manifest_list.first() else {
		return Ok(newest(edition_map));
	};
	let table_list = manifest_list
		.iter()
		.map(NearestConfig::table)
		.collect::<Result<Vec<_>, _>>()?;
	let found = table_list
		.first()
		.and_then(|manifest| match Declared::read(manifest) {
			Declared::Edition(edition) => Some(edition),
			Declared::Inherited => Declared::inherited(table_list.iter()),
			Declared::Missing => workspace_edition(manifest).or_else(|| newest(edition_map)),
		});
	if found.is_none() && formatter_config_names_it(input)? {
		return Ok(None);
	}
	let expected = format!(
		"{path} names none, write one of {list}",
		path = nearest.path.display(),
		list = EDITION_LIST.join(", ")
	);
	required(found, EDITION, &expected).map(Some)
}

pub(super) fn given_edition(input: &PresetInput<'_>) -> Result<Option<String>, String> {
	choice(input, EDITION, EDITION_LIST)
}

fn formatter_config_names_it(input: &PresetInput<'_>) -> Result<bool, String> {
	NearestConfig::used(input, RUSTFMT_CONFIG).map_or(Ok(false), |config| {
		config.table().map(|table| table.contains_key(EDITION))
	})
}

fn newest(edition_map: &EditionMap) -> Option<String> {
	edition_map.values().max().cloned()
}

fn workspace_edition(manifest: &Table) -> Option<String> {
	workspace(manifest)?
		.get("package")?
		.get(EDITION)?
		.as_str()
		.map(str::to_owned)
}
