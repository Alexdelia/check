use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NixSetting {
	pub path: PathBuf,
	pub text: String,
}
