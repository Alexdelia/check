use std::path::PathBuf;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CopyRequest {
	pub environment_list: Vec<PathBuf>,
	pub forgets_state: bool,
	pub ignored_list: Vec<PathBuf>,
	pub neighbor_list: Vec<PathBuf>,
}
