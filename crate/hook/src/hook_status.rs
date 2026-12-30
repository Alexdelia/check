use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::hook_file::{HookFile, HookOwner};
use crate::hook_script::hook_script;
use crate::legacy_warning::legacy_warning;
use crate::lossy_path::lossy_path;
use crate::{HookError, HookEvent};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HookState {
	Current,
	Foreign,
	Missing,
	Outdated,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct HookStatus {
	pub event: HookEvent,
	#[serde(serialize_with = "lossy_path")]
	pub path: PathBuf,
	pub state: HookState,
	pub warning: Option<String>,
}

pub(crate) fn status_list(
	directory: &Path,
	program: &Path,
	setting: Option<&Path>,
) -> Result<Vec<HookStatus>, HookError> {
	HookEvent::list()
		.into_iter()
		.map(|event| {
			let path = event.hook_path(directory);
			let script = hook_script(event, program, setting)?;
			Ok(HookStatus {
				event,
				state: state(HookFile::read(&path)?.as_ref(), &script),
				path,
				warning: legacy_warning(directory, event),
			})
		})
		.collect()
}

fn state(file: Option<&HookFile>, script: &[u8]) -> HookState {
	match file {
		None => HookState::Missing,
		Some(found) if found.is_current(script) => HookState::Current,
		Some(found) if found.owner() == HookOwner::Check => HookState::Outdated,
		Some(_) => HookState::Foreign,
	}
}
