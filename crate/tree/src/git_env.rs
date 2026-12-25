use std::path::Path;

use capture::Call;

pub(crate) const INDEX_FILE: &str = "GIT_INDEX_FILE";
pub(crate) const LOCAL_ENV_LIST: [&str; 15] = [
	"GIT_ALTERNATE_OBJECT_DIRECTORIES",
	"GIT_COMMON_DIR",
	"GIT_CONFIG",
	"GIT_CONFIG_COUNT",
	"GIT_CONFIG_PARAMETERS",
	"GIT_DIR",
	"GIT_GRAFT_FILE",
	"GIT_IMPLICIT_WORK_TREE",
	INDEX_FILE,
	NO_REPLACEMENT,
	"GIT_OBJECT_DIRECTORY",
	"GIT_PREFIX",
	"GIT_REPLACE_REF_BASE",
	"GIT_SHALLOW_FILE",
	"GIT_WORK_TREE",
];
pub(crate) const NO_REPLACEMENT: &str = "GIT_NO_REPLACE_OBJECTS";
const PATH_MEANING_ENV_LIST: [&str; 5] = [
	"GIT_ATTR_SOURCE",
	"GIT_GLOB_PATHSPECS",
	"GIT_ICASE_PATHSPECS",
	"GIT_LITERAL_PATHSPECS",
	"GIT_NOGLOB_PATHSPECS",
];

pub(crate) const STEADY_CONFIG_LIST: [Config; 5] = [
	("core.checkStat", "default"),
	("core.fsmonitor", "false"),
	("core.hooksPath", "/dev/null"),
	("core.ignoreCase", "false"),
	("core.trustctime", "true"),
];

pub(crate) type Config = (&'static str, &'static str);

pub(crate) fn quiet(call: Call) -> Call {
	call.env("GIT_OPTIONAL_LOCKS", "0").env("LC_ALL", "C")
}

pub(crate) fn scrubbed(call: Call) -> Call {
	quiet(
		LOCAL_ENV_LIST
			.into_iter()
			.chain(PATH_MEANING_ENV_LIST)
			.fold(call, Call::env_remove)
			.env(NO_REPLACEMENT, "1"),
	)
}

pub(crate) fn with_index(call: Call, index_file: Option<&Path>) -> Call {
	match index_file {
		Some(path) => call.env(INDEX_FILE, path),
		None => call,
	}
}

pub(crate) fn with_config(call: Call, config_list: &[Config]) -> Call {
	config_list.iter().enumerate().fold(
		call.env("GIT_CONFIG_COUNT", config_list.len().to_string()),
		|configured, (position, config)| {
			configured
				.env(format!("GIT_CONFIG_KEY_{position}"), config.0)
				.env(format!("GIT_CONFIG_VALUE_{position}"), config.1)
		},
	)
}
