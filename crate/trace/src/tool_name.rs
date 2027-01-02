use std::ffi::OsStr;

const NAME_LIST: [&str; 6] = [
	".flutter-plugins-dependencies",
	".hypothesis",
	".mypy_cache",
	".pytest_cache",
	".ruff_cache",
	"__pycache__",
];

#[must_use]
pub fn is_tool_state(name: &OsStr) -> bool {
	NAME_LIST.iter().any(|known| name == *known)
}
