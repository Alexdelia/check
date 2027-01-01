mod check;
mod option;
mod preset_file;
mod setting_file;

use std::sync::LazyLock;

use crate::key::Key;

pub(crate) use option::EDITION_LIST;

pub static KEY_LIST: LazyLock<Vec<Key>> = LazyLock::new(|| {
	[
		setting_file::LIST,
		check::LIST,
		option::LIST,
		preset_file::LIST,
	]
	.concat()
});
