use std::path::PathBuf;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingRequest {
	pub is_hook: bool,
	pub typed: Option<PathBuf>,
	pub variable: Option<PathBuf>,
}
