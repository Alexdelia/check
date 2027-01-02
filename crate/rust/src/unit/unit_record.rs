use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use trace::RecordedInput;

use crate::unit::file_state::{FileStateMap, file_state_map};
use crate::unit::unit_place::UnitPlace;

const DRAFT: &str = "draft";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct ListedText {
	pub folder: PathBuf,
	pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct UnitRecord {
	pub input: RecordedInput,
	pub is_traced: bool,
	pub listed: Option<ListedText>,
	pub state_map: FileStateMap,
}

impl UnitRecord {
	pub(super) fn keep(&self, unit: &UnitPlace) -> io::Result<()> {
		let path = unit.record_file();
		let draft = path.with_extension(DRAFT);
		fs::write(&draft, serde_json::to_vec(self)?)?;
		fs::rename(draft, path)
	}

	pub(super) fn read(unit: &UnitPlace) -> Option<Self> {
		let text = fs::read(unit.record_file()).ok()?;
		let known: Self = serde_json::from_slice(&text).ok()?;
		(state_map(unit).ok()? == known.state_map).then_some(known)
	}
}

pub(super) fn state_map(unit: &UnitPlace) -> io::Result<FileStateMap> {
	let base = unit
		.fingerprint
		.parent()
		.and_then(Path::parent)
		.unwrap_or(&unit.fingerprint);
	file_state_map(base, &unit.file_list()?)
}
