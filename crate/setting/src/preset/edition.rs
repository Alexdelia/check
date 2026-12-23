use toml::{Table, Value};

use crate::PresetInput;
use crate::preset::nearest_config::NearestConfig;
use crate::preset::option_value::{choice, required};

const EDITION: &str = "edition";
const EDITION_LIST: &[&str] = &["2015", "2018", "2021", "2024"];
const EDITION_WITHOUT_KEY: &str = "2015";
const MANIFEST: &str = "Cargo.toml";
pub(super) const RUSTFMT_CONFIG: &[&str] = &[".rustfmt.toml", "rustfmt.toml"];

enum Declared {
	Edition(String),
	Inherited,
	Missing,
}

impl Declared {
	fn read(manifest: &Table) -> Self {
		if let Some(edition) = workspace_edition(manifest) {
			return Self::Edition(edition);
		}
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

pub(super) fn edition(input: &PresetInput<'_>) -> Result<Option<String>, String> {
	if let Some(given) = choice(input, EDITION, EDITION_LIST)? {
		return Ok(Some(given));
	}
	let mut manifest_list = NearestConfig::list(input, &[MANIFEST]);
	let Some(nearest) = manifest_list.next() else {
		return Ok(None);
	};
	let found = match Declared::read(&nearest.table()?) {
		Declared::Edition(edition) => Some(edition),
		Declared::Inherited => inherited_edition(manifest_list)?,
		Declared::Missing => None,
	};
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

fn formatter_config_names_it(input: &PresetInput<'_>) -> Result<bool, String> {
	NearestConfig::used(input, RUSTFMT_CONFIG).map_or(Ok(false), |config| {
		config.table().map(|table| table.contains_key(EDITION))
	})
}

fn inherited_edition(
	parent_list: impl Iterator<Item = NearestConfig>,
) -> Result<Option<String>, String> {
	for parent in parent_list {
		let manifest = parent.table()?;
		if manifest.contains_key("workspace") {
			return Ok(workspace_edition(&manifest));
		}
	}
	Ok(None)
}

fn workspace_edition(manifest: &Table) -> Option<String> {
	manifest
		.get("workspace")?
		.get("package")?
		.get(EDITION)?
		.as_str()
		.map(str::to_owned)
}
