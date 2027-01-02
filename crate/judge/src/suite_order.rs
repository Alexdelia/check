use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::LazyLock;

static NO_PATH: LazyLock<BTreeSet<PathBuf>> = LazyLock::new(BTreeSet::new);

#[derive(Clone, Copy, Debug)]
pub struct SuiteOrder<'call> {
	pub edited_set: &'call BTreeSet<PathBuf>,
	pub failed_list: &'call [String],
	pub filter: Option<&'call str>,
}

impl Default for SuiteOrder<'_> {
	fn default() -> Self {
		Self {
			edited_set: &NO_PATH,
			failed_list: &[],
			filter: None,
		}
	}
}
