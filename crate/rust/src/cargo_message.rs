use std::path::PathBuf;

use serde::Deserialize;

const EXAMPLE_KIND: &str = "example";
const LINE_START: &[u8] = b"{\"reason\":";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct CargoLog {
	pub artifact_list: Vec<Artifact>,
	pub script_list: Vec<ScriptRun>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Artifact {
	pub example: Option<PathBuf>,
	pub file_list: Vec<PathBuf>,
	pub package: String,
	pub source: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ScriptRun {
	pub output_folder: PathBuf,
	pub package: String,
}

#[derive(Debug, Deserialize)]
struct Message {
	executable: Option<PathBuf>,
	#[serde(default)]
	filenames: Vec<PathBuf>,
	out_dir: Option<PathBuf>,
	package_id: Option<String>,
	target: Option<MessageTarget>,
}

#[derive(Debug, Deserialize)]
struct MessageTarget {
	kind: Vec<String>,
	src_path: PathBuf,
}

impl CargoLog {
	fn add(&mut self, message: Message) {
		let Some(package) = message.package_id else {
			return;
		};
		match (message.target, message.out_dir) {
			(None, None) => {}
			(None, Some(output_folder)) => self.script_list.push(ScriptRun {
				output_folder,
				package,
			}),
			(Some(target), _) => self.artifact_list.push(Artifact {
				example: message
					.executable
					.filter(|_| target.kind.iter().any(|kind| kind == EXAMPLE_KIND)),
				file_list: message.filenames,
				package,
				source: target.src_path,
			}),
		}
	}

	pub(crate) fn read(stdout: &[u8]) -> Self {
		let mut log = Self::default();
		for line in stdout.split(|byte| *byte == b'\n') {
			if is_message(line)
				&& let Ok(message) = serde_json::from_slice(line)
			{
				log.add(message);
			}
		}
		log
	}
}

pub(crate) fn is_message(line: &[u8]) -> bool {
	line.starts_with(LINE_START)
}
