use std::fs::Metadata;
use std::os::unix::fs::PermissionsExt as _;

pub(crate) const ALL: u32 = 0o111;
const OWNER: u32 = 0o100;

pub(crate) fn execute_bit_set(metadata: &Metadata) -> u32 {
	metadata.permissions().mode() & ALL
}

pub(crate) fn execute_bit_set_of_git(metadata: &Metadata) -> u32 {
	if execute_bit_set(metadata) & OWNER == 0 {
		0
	} else {
		ALL
	}
}
