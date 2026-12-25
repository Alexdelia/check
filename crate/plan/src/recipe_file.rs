use std::ffi::OsStr;
use std::path::Path;

use serde_json::Value;

const SCRIPT_KEY: &str = "scripts";
const RUNNER_LIST: [Runner; 5] = [
	Runner {
		extension: Some("mk"),
		name_list: &["GNUmakefile", "Makefile", "makefile"],
		word_list: &["gmake", "gnumake", "make"],
	},
	Runner {
		extension: Some("just"),
		name_list: &[".justfile", "Justfile", "justfile"],
		word_list: &["just"],
	},
	Runner {
		extension: None,
		name_list: &[
			"Taskfile.dist.yaml",
			"Taskfile.dist.yml",
			"Taskfile.yaml",
			"Taskfile.yml",
			"taskfile.yaml",
			"taskfile.yml",
		],
		word_list: &["task"],
	},
	Runner {
		extension: Some("rake"),
		name_list: &["Rakefile", "Rakefile.rb", "rakefile", "rakefile.rb"],
		word_list: &["rake"],
	},
	Runner {
		extension: None,
		name_list: &[PACKAGE_FILE],
		word_list: &["bun", "npm", "pnpm", "yarn"],
	},
];
const PACKAGE_FILE: &str = "package.json";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Runner {
	extension: Option<&'static str>,
	name_list: &'static [&'static str],
	word_list: &'static [&'static str],
}

impl Runner {
	pub(crate) fn named_list(holds_word: impl Fn(&str) -> bool) -> Vec<Self> {
		RUNNER_LIST
			.into_iter()
			.filter(|runner| runner.word_list.iter().any(|word| holds_word(word)))
			.collect()
	}

	pub(crate) fn reads(&self, path: &Path) -> bool {
		let is_named = path
			.file_name()
			.is_some_and(|name| self.name_list.iter().any(|known| name == *known));
		is_named
			|| self
				.extension
				.is_some_and(|extension| path.extension() == Some(OsStr::new(extension)))
	}
}

pub(crate) fn command_text(path: &Path, content: Vec<u8>) -> Vec<u8> {
	if path.file_name() != Some(OsStr::new(PACKAGE_FILE)) {
		return content;
	}
	serde_json::from_slice::<Value>(&content).map_or(content, |package| {
		package
			.get(SCRIPT_KEY)
			.map_or_default(ToString::to_string)
			.into_bytes()
	})
}
