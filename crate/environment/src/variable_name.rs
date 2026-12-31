use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

pub(crate) const CERTIFICATE_LIST: [&str; 2] = ["NIX_SSL_CERT_FILE", "SSL_CERT_FILE"];
const GIT_LOCAL_LIST: [&str; 15] = [
	"GIT_ALTERNATE_OBJECT_DIRECTORIES",
	"GIT_COMMON_DIR",
	"GIT_CONFIG",
	"GIT_CONFIG_COUNT",
	"GIT_CONFIG_PARAMETERS",
	"GIT_DIR",
	"GIT_GRAFT_FILE",
	"GIT_IMPLICIT_WORK_TREE",
	"GIT_INDEX_FILE",
	"GIT_NO_REPLACE_OBJECTS",
	"GIT_OBJECT_DIRECTORY",
	"GIT_PREFIX",
	"GIT_REPLACE_REF_BASE",
	"GIT_SHALLOW_FILE",
	"GIT_WORK_TREE",
];
const GIVEN_LATER_LIST: [&str; 3] = ["CARGO_BUILD_JOBS", "CARGO_TARGET_DIR", "CHECK_WRAPPER_PATH"];
pub(crate) const HOME: &str = "HOME";
pub(crate) const USER_FOLDER_LIST: [&str; 5] = [
	"XDG_CACHE_HOME",
	"XDG_CONFIG_HOME",
	"XDG_DATA_HOME",
	"XDG_RUNTIME_DIR",
	"XDG_STATE_HOME",
];
const OWN_START: &[u8] = b"CHECK_";
pub(crate) const SEARCH_PATH: &str = "PATH";
pub(crate) const TEMPORARY_LIST: [&str; 4] = ["TEMP", "TEMPDIR", "TMP", "TMPDIR"];

fn is_among(name: &OsStr, name_list: &[&str]) -> bool {
	name_list.iter().any(|known| name == *known)
}

pub(crate) fn is_barred(name: &OsStr) -> bool {
	is_reserved(name) || is_among(name, &GIT_LOCAL_LIST) || name.as_bytes().starts_with(OWN_START)
}

pub(crate) fn is_reserved(name: &OsStr) -> bool {
	name == SEARCH_PATH || is_among(name, &TEMPORARY_LIST) || is_among(name, &GIVEN_LATER_LIST)
}
