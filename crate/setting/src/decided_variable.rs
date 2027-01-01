use crate::SettingError;
use crate::entry::Entry;

const PROGRAM_HELP: &str = "remove it, name the programs it starts: program = [\"x\"], a script of \
	the repo is started by its path: command = [\"{root}/bin/x\"]";
const SLOT_HELP: &str = "remove it, 'slot' says how many processor slots the check takes";
const TARGET_HELP: &str = "remove it, each cargo check has its own target folder";
const TEMPORARY_HELP: &str = "remove it, TMPDIR is already a private folder, give it to another \
	variable with env = { NAME = \"{tmp}\" }";
const WRAPPER_HELP: &str = "remove it, only the package of check sets it";

pub(crate) const DECIDED_LIST: [&str; 8] = [
	"CARGO_BUILD_JOBS",
	"CARGO_TARGET_DIR",
	"CHECK_WRAPPER_PATH",
	"PATH",
	"TEMP",
	"TEMPDIR",
	"TMP",
	"TMPDIR",
];

pub(crate) fn verify_variable(entry: &Entry<'_>) -> Result<(), SettingError> {
	let help = match entry.key {
		"CARGO_BUILD_JOBS" => SLOT_HELP,
		"CARGO_TARGET_DIR" => TARGET_HELP,
		"CHECK_WRAPPER_PATH" => WRAPPER_HELP,
		"PATH" => PROGRAM_HELP,
		"TEMP" | "TEMPDIR" | "TMP" | "TMPDIR" => TEMPORARY_HELP,
		_ => return Ok(()),
	};
	Err(entry
		.key_error(format!(
			"'{name}' cannot be set in 'env', check decides its value",
			name = entry.key
		))
		.with_help(help))
}
