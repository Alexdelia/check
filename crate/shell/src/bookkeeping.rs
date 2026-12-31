use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

const NAME_LIST: [&str; 6] = ["MISE_SHELL", "OLDPWD", "PWD", "SHLVL", "UV", "_"];
const PREFIX_LIST: [&[u8]; 2] = [b"DIRENV_", b"__MISE_"];

pub(crate) fn is_bookkeeping(name: &OsStr) -> bool {
	NAME_LIST.iter().any(|known| name == *known)
		|| PREFIX_LIST
			.iter()
			.any(|prefix| name.as_bytes().starts_with(prefix))
}
