use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

const NAME_LIST: [&str; 16] = [
	"DEVENV_CMDLINE",
	"DIRENV_DIFF",
	"DIRENV_DIR",
	"DIRENV_DUMP_FILE_PATH",
	"DIRENV_FILE",
	"DIRENV_IN_ENVRC",
	"DIRENV_LAYOUT",
	"DIRENV_REQUIRED",
	"DIRENV_WATCHES",
	"MISE_SHELL",
	"OLDPWD",
	"PIXI_IN_SHELL",
	"PWD",
	"SHLVL",
	"UV",
	"_",
];
const PREFIX_LIST: [&[u8]; 2] = [b"CONDA_ENV_SHLVL_", b"__MISE_"];

#[must_use]
pub fn is_bookkeeping(name: &OsStr) -> bool {
	NAME_LIST.iter().any(|known| name == *known)
		|| PREFIX_LIST
			.iter()
			.any(|prefix| name.as_bytes().starts_with(prefix))
}
