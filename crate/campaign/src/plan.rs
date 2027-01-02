use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::answer::NameSource;
use crate::reader::Reader;
use crate::trouble::{Attempt, OnDisk as _, Trouble};

const DEFAULT_LIMIT_SECOND: u64 = 900;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
	pub check: BTreeMap<String, PlainCheck>,
	#[serde(default)]
	pub commit: Option<String>,
	#[serde(default)]
	pub count: Vec<String>,
	#[serde(default)]
	pub environment: BTreeMap<String, String>,
	#[serde(default)]
	pub folder: Option<PathBuf>,
	#[serde(default)]
	pub home_state: Vec<PathBuf>,
	#[serde(default)]
	pub ignored: Vec<IgnoredInput>,
	pub image: String,
	#[serde(default = "default_limit")]
	pub limit: u64,
	#[serde(default)]
	pub prepare: Vec<Vec<String>>,
	#[serde(default)]
	pub refresh: Vec<Vec<String>>,
	#[serde(default)]
	pub replay: usize,
	#[serde(default)]
	pub setting: Option<String>,
	pub source: Vec<String>,
	#[serde(default)]
	pub url: Option<String>,
	#[serde(default)]
	pub variant: Vec<SettingVariant>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlainCheck {
	pub command: Vec<String>,
	#[serde(default)]
	pub finding: bool,
	#[serde(default)]
	pub reader: Reader,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IgnoredInput {
	pub path: PathBuf,
	#[serde(default)]
	pub text: Option<String>,
	#[serde(default)]
	pub variant: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SettingVariant {
	pub command: BTreeMap<String, Vec<String>>,
	pub setting: String,
}

#[derive(Clone, Debug)]
pub(crate) struct PlanFile {
	pub name: String,
	pub path: PathBuf,
	pub plan: Plan,
	pub text: String,
}

impl PlainCheck {
	pub(crate) const fn name_source(&self) -> NameSource {
		if self.finding {
			NameSource::Finding
		} else {
			NameSource::FindingOrLog
		}
	}
}

impl Plan {
	pub(crate) const fn limit(&self) -> Duration {
		Duration::from_secs(self.limit)
	}

	pub(crate) fn parsed(text: &str, path: &Path) -> Attempt<Self> {
		let refused = |reason: String| {
			Trouble::Plan(format!(
				"{path}: {reason}",
				path = path.display(),
				reason = reason.trim()
			))
		};
		let plan: Self = toml::from_str(text).map_err(|error| refused(error.to_string()))?;
		if plan.url.is_some() == plan.folder.is_some() {
			return Err(refused("name 1 of `url` and `folder`".to_owned()));
		}
		if plan.url.is_some() && plan.commit.is_none() {
			return Err(refused("`url` needs `commit`".to_owned()));
		}
		if plan.check.is_empty() || plan.source.is_empty() {
			return Err(refused("`check` and `source` name nothing".to_owned()));
		}
		if plan
			.check
			.values()
			.map(|check| &check.command)
			.chain(&plan.prepare)
			.chain(&plan.refresh)
			.chain(
				plan.variant
					.iter()
					.flat_map(|variant| variant.command.values()),
			)
			.any(Vec::is_empty)
		{
			return Err(refused("a command is empty".to_owned()));
		}
		if let Some(reason) = plan.variant_refusal() {
			return Err(refused(reason));
		}
		Ok(plan)
	}

	fn variant_refusal(&self) -> Option<String> {
		let base = self.setting.as_ref();
		if base.is_none() && !self.variant.is_empty() {
			return Some("`variant` needs `setting`".to_owned());
		}
		if self
			.variant
			.iter()
			.any(|variant| base == Some(&variant.setting))
		{
			return Some("a `variant` has the `setting` of the plan".to_owned());
		}
		self.variant
			.iter()
			.flat_map(|variant| variant.command.keys())
			.find(|name| !self.check.contains_key(*name))
			.map(|name| format!("a `variant` names `{name}`, which is no check of the plan"))
	}
}

impl PlanFile {
	pub(crate) fn edit_folder(&self) -> PathBuf {
		self.near("../edit").join(&self.name)
	}

	pub(crate) fn near(&self, path: &str) -> PathBuf {
		self.path
			.parent()
			.unwrap_or_else(|| Path::new("."))
			.join(path)
	}

	pub(crate) fn read(path: &Path) -> Attempt<Self> {
		let full = path.canonicalize().at("read", path)?;
		let text = fs::read_to_string(&full).at("read", &full)?;
		Ok(Self {
			name: full
				.file_stem()
				.unwrap_or_default()
				.to_string_lossy()
				.into_owned(),
			plan: Plan::parsed(&text, &full)?,
			path: full,
			text,
		})
	}
}

const fn default_limit() -> u64 {
	DEFAULT_LIMIT_SECOND
}
