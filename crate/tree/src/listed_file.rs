use std::path::PathBuf;

use crate::Entry;
use crate::sight::Sight;

#[derive(Clone, Debug)]
pub(crate) struct ListedFile {
	pub entry: Entry,
	pub path: PathBuf,
	pub sight: Option<Sight>,
}
