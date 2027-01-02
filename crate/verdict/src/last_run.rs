use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::check_map_file::{exchange, read};

const FILE_NAME: &str = "last.json";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LastRun {
	pub check_map: BTreeMap<String, LastEnd>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LastEnd {
	pub failed_list: Vec<String>,
	pub outcome: LastOutcome,
	pub took_ms: u64,
	pub written_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LastOutcome {
	Broken,
	Cut,
	Failed,
	Passed,
}

impl LastRun {
	pub fn keep(folder: &Path, check: &str, end: LastEnd) -> io::Result<()> {
		exchange(&folder.join(FILE_NAME), check, |_: Option<LastEnd>| {
			Some(end)
		})
	}

	#[must_use]
	pub fn read(folder: &Path) -> Self {
		Self {
			check_map: read(&folder.join(FILE_NAME)),
		}
	}
}
