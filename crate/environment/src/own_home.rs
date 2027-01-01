use std::path::{Path, PathBuf};

use tempfile::tempfile_in;

use crate::Caller;
use crate::variable_name::HOME;

fn can_hold_a_file(folder: &Path) -> bool {
	tempfile_in(folder).is_ok()
}

pub(crate) fn own_home(caller: &Caller) -> Option<PathBuf> {
	wanted_home(caller).filter(|home| can_hold_a_file(home))
}

#[must_use]
pub fn unusable_home(caller: &Caller) -> Option<PathBuf> {
	wanted_home(caller).filter(|home| !can_hold_a_file(home))
}

pub(crate) fn wanted_home(caller: &Caller) -> Option<PathBuf> {
	caller
		.variable(HOME)
		.map(PathBuf::from)
		.filter(|home| home.is_absolute())
		.or_else(|| caller.account_home.clone())
}
