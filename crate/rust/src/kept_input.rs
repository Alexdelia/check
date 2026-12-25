use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use tree::ObjectId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct KeptInput {
	pub environment: String,
	pub input_map: BTreeMap<PathBuf, ObjectId>,
	pub setting: String,
	pub started: SystemTime,
}

#[derive(Debug, Deserialize, Serialize)]
struct Written {
	#[serde(default)]
	environment: String,
	input_map: BTreeMap<String, String>,
	#[serde(default)]
	setting: String,
	started: SystemTime,
}

impl KeptInput {
	pub(crate) fn from_json(json: &[u8]) -> Option<Self> {
		let written: Written = serde_json::from_slice(json).ok()?;
		Some(Self {
			environment: written.environment,
			input_map: written
				.input_map
				.iter()
				.map(|(path, id)| Some((path_of(path)?, ObjectId::parse(id.as_bytes())?)))
				.collect::<Option<_>>()?,
			setting: written.setting,
			started: written.started,
		})
	}

	pub(crate) fn to_json(&self) -> serde_json::Result<Vec<u8>> {
		serde_json::to_vec(&Written {
			environment: self.environment.clone(),
			input_map: self
				.input_map
				.iter()
				.map(|(path, id)| (text_of(path), id.to_string()))
				.collect(),
			setting: self.setting.clone(),
			started: self.started,
		})
	}
}

fn path_of(text: &str) -> Option<PathBuf> {
	let byte_list: Vec<u8> = text
		.chars()
		.map(|character| u8::try_from(character).ok())
		.collect::<Option<_>>()?;
	Some(OsString::from_vec(byte_list).into())
}

fn text_of(path: &Path) -> String {
	path.as_os_str()
		.as_bytes()
		.iter()
		.copied()
		.map(char::from)
		.collect()
}
