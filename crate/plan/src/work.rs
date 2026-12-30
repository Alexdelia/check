use std::os::unix::ffi::OsStrExt as _;

use once::{Key, KeyEncoder};
use workspace::Workspace;

use crate::part_draft::FORMAT_VERSION;

const DOMAIN: &str = "check work";
const PLACE_DOMAIN: &str = "check work in a worktree";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Work {
	pub anywhere: Key,
	pub in_place: Key,
}

impl Work {
	pub(crate) fn of(workspace: &Workspace, name: &str) -> Self {
		let mut anywhere = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
		anywhere.push_key(&workspace.repository.id);
		anywhere.push_text(name);
		let mut in_place = KeyEncoder::new(PLACE_DOMAIN, FORMAT_VERSION);
		in_place.push_key(&workspace.repository.id);
		in_place.push_byte_list(workspace.root.as_os_str().as_bytes());
		in_place.push_text(name);
		Self {
			anywhere: anywhere.key(),
			in_place: in_place.key(),
		}
	}
}
