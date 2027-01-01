use std::path::PathBuf;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OpenCause {
	pub detail_list: Vec<String>,
	pub log: Option<PathBuf>,
}
