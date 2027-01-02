use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use policy::Policy;

use crate::check_key::unusable_key;
use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::folder_choice::FolderSource;
use crate::glob_cache::GlobCache;
use crate::gone_key::shares_free_slot;
use crate::message_key::verify_message_key;
use crate::origin::Origin;
use crate::pattern::is_negated;
use crate::preset::Catalog;
use crate::preset_kind::PresetKind;
use crate::project_view::ProjectView;
use crate::selection::{Selection, SelectionSource};
use crate::subject::Subject;
use crate::tool_kind::{own_command, own_format, tuned};
use crate::{
	CacheRule, Check, Kind, PartialExclude, Preset, PresetReach, SettingError, Stage, UnitRule,
};

const NETWORK_PASS_AGE: Duration = Duration::from_hours(24);

pub(crate) struct CheckBuilder<'text> {
	pub cache: GlobCache,
	pub catalog: Catalog,
	pub exclude: Arc<PartialExclude>,
	pub project: ProjectView<'text>,
	pub timeout: Duration,
}

impl CheckBuilder<'_> {
	fn assembled(
		&self,
		name: &str,
		value: &CheckValue,
		preset: Option<&Preset>,
		(kind, selection, stage): (Kind, Selection, Stage),
		folder_set: BTreeSet<PathBuf>,
	) -> Check {
		let network = value
			.network
			.unwrap_or_else(|| preset.is_some_and(|found| found.network));
		let given_slot = value.slot.filter(|_| !shares_free_slot(&kind));
		Check {
			after_list: value.after.clone().unwrap_or_default(),
			cache: if stage == Stage::Message && preset.is_none() {
				CacheRule::Never
			} else {
				cache(value.cache, preset, network)
			},
			description: value
				.description
				.clone()
				.or_else(|| preset.map(|found| found.description.to_owned())),
			directory: value.directory.clone().unwrap_or_default(),
			env_map: value.env.clone(),
			exclude_list: selection.exclude_list,
			file: selection.file,
			folder_set,
			glob_list: selection.glob_list,
			hint: value
				.hint
				.clone()
				.or_else(|| preset.and_then(|found| found.hint).map(str::to_owned)),
			input: selection.input,
			is_slot_fixed: given_slot.is_some(),
			kind,
			lane: value
				.lane
				.clone()
				.or_else(|| preset.and_then(|found| found.lane).map(str::to_owned)),
			name: name.to_owned(),
			network,
			own_exclude: selection.own_exclude,
			pass_env_list: pass_env_list(value.pass_env.as_deref(), preset),
			preset: preset.map(|found| found.name.to_owned()),
			recorded: selection.recorded,
			slot: given_slot.or_else(|| preset?.slot),
			stage,
			start: preset
				.and_then(|found| found.judge.tool())
				.map_or_default(|tool| tool.start),
			timeout: Some(value.timeout.unwrap_or(self.timeout)),
			unit: selection.unit,
		}
	}

	pub(crate) fn check(&self, table: &CheckTable<'_>) -> Result<Option<Check>, SettingError> {
		let value = CheckValue::read(table, &self.project)?;
		let origin = Origin::find(table, &value, self.catalog)?;
		let folder_set = self
			.folder_set(&value, &origin)
			.map_err(|cause| table.place.error(cause))?;
		let built = self.kind(table, &value, &origin, &folder_set);
		verify_key(table, &origin, built.is_ok())?;
		if value.enable == Some(false) {
			return Ok(None);
		}
		let (judge, reach) = built?;
		verify_file(table, &value, &judge)?;
		verify_message_key(table, &value, &origin)?;
		let selection = SelectionSource {
			cache: &self.cache,
			global_exclude: &self.exclude,
			origin,
			project: &self.project,
			reach: &reach,
			value: &value,
		}
		.find(table)?;
		let stage = stage(table, &value, &origin, &judge, &selection.unit)?;
		let kind = tuned(judge, table, &value, &selection.unit)?;
		Ok(Some(self.assembled(
			table.name,
			&value,
			origin.preset(),
			(kind, selection, stage),
			folder_set,
		)))
	}

	fn folder_set(
		&self,
		value: &CheckValue,
		origin: &Origin<'_>,
	) -> Result<BTreeSet<PathBuf>, String> {
		FolderSource {
			cache: &self.cache,
			global_exclude: &self.exclude,
			preset: origin.preset(),
			project: &self.project,
			value,
		}
		.folder_set()
	}

	fn kind(
		&self,
		table: &CheckTable<'_>,
		value: &CheckValue,
		origin: &Origin<'_>,
		folder_set: &BTreeSet<PathBuf>,
	) -> Result<(Kind, PresetReach), SettingError> {
		match *origin {
			Origin::Command(argv) => Ok((own_command(argv), PresetReach::default())),
			Origin::Format(argv) => Ok((own_format(argv), PresetReach::default())),
			Origin::Preset(preset) => {
				PresetKind::new(preset, table, value, (&self.project, folder_set))?
					.build(table, value)
			}
		}
	}
}

fn cache(given: Option<CacheRule>, preset: Option<&Preset>, network: bool) -> CacheRule {
	let base = preset.map_or(CacheRule::Content, |found| found.cache);
	given.unwrap_or_else(|| {
		if network && base == CacheRule::Content {
			CacheRule::For(NETWORK_PASS_AGE)
		} else {
			base
		}
	})
}

fn pass_env_list(given: Option<&[String]>, preset: Option<&Preset>) -> Vec<String> {
	preset
		.map_or(&[][..], |found| found.env)
		.iter()
		.map(|&name| name.to_owned())
		.chain(given.unwrap_or_default().iter().cloned())
		.collect::<BTreeSet<_>>()
		.into_iter()
		.collect()
}

fn stage(
	table: &CheckTable<'_>,
	value: &CheckValue,
	origin: &Origin<'_>,
	kind: &Kind,
	unit: &UnitRule,
) -> Result<Stage, SettingError> {
	let own_default = if *unit == UnitRule::File {
		Stage::Commit
	} else {
		Stage::Push
	};
	let default = origin.preset().map_or(own_default, |preset| preset.stage);
	let wanted = value.stage.unwrap_or(default);
	let judges_message = matches!(*kind, Kind::Policy(Policy::CommitMessage(_)));
	let is_own = matches!(*origin, Origin::Command(_));
	if is_own || judges_message == (wanted == Stage::Message) {
		return Ok(wanted);
	}
	let place = table.place_of("stage");
	Err(if judges_message {
		place
			.error(format!(
				"'{name}' judges the commit message, its stage is always 'message'",
				name = table.name
			))
			.with_help("remove the key 'stage'")
	} else {
		place
			.error("stage 'message' is for 'commit-message' and a 'command' of your own")
			.with_help("stages: commit, push, manual")
	})
}

fn verify_file(
	table: &CheckTable<'_>,
	value: &CheckValue,
	kind: &Kind,
) -> Result<(), SettingError> {
	let needs_file = matches!(*kind, Kind::Policy(Policy::Sorted));
	let names_file = value.file.as_ref().is_some_and(|file| {
		!file.regex_list.is_empty() || file.glob_list.iter().any(|glob| !is_negated(glob))
	});
	if !needs_file || names_file {
		return Ok(());
	}
	Err(table
		.place
		.error(format!("'{name}' needs the key 'file'", name = table.name))
		.with_help("say which files it judges: file = [\"requirements.txt\"]"))
}

fn verify_key(
	table: &CheckTable<'_>,
	origin: &Origin<'_>,
	is_built: bool,
) -> Result<(), SettingError> {
	let subject = match *origin {
		Origin::Preset(_) if !is_built => Subject::PresetCommand,
		Origin::Command(_) | Origin::Format(_) | Origin::Preset(_) => Subject::of(origin),
	};
	let mut entry_list: Vec<_> = table.entry_map.values().collect();
	entry_list.sort_by_key(|entry| entry.key_place.offset);
	entry_list
		.into_iter()
		.find_map(|entry| unusable_key(entry, table.name, origin.preset(), subject))
		.map_or(Ok(()), Err)
}
