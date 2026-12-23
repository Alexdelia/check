use std::path::PathBuf;

use serde::Serialize;

use crate::HookEvent;
use crate::lossy_path::lossy_path;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HookAction {
	Created,
	Kept,
	KeptAside,
	Removed,
	Replaced,
	Restored,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct HookChange {
	pub action: HookAction,
	pub event: HookEvent,
	#[serde(serialize_with = "lossy_path")]
	pub path: PathBuf,
	pub warning: Option<String>,
}
