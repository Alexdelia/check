use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use crate::project::Project;

const ENTRY: u64 = BASE + HEADER_LENGTH;
const BASE: u64 = 0x40_0000;
const HEADER_LENGTH: u64 = 120;
const SETUP_THEN_EXIT: [u8; 26] = [
	0xb8, 0xa9, 0x01, 0x00, 0x00, 0xbf, 0x01, 0x00, 0x00, 0x00, 0xbe, 0x00, 0x08, 0x40, 0x00, 0x0f,
	0x05, 0xb8, 0x3c, 0x00, 0x00, 0x00, 0x31, 0xff, 0x0f, 0x05,
];

fn header() -> Vec<u8> {
	let mut text = b"\x7fELF\x02\x01\x01".to_vec();
	text.resize(16, 0);
	for half in [2_u16, 62] {
		text.extend(half.to_le_bytes());
	}
	text.extend(1_u32.to_le_bytes());
	for word in [ENTRY, 64, 0] {
		text.extend(word.to_le_bytes());
	}
	text.extend(0_u32.to_le_bytes());
	for half in [64_u16, 56, 1, 64, 0, 0] {
		text.extend(half.to_le_bytes());
	}
	for word in [1_u32, 7] {
		text.extend(word.to_le_bytes());
	}
	for word in [0, BASE, BASE, HEADER_LENGTH + 26, 0x2000, 0x1000] {
		text.extend(word.to_le_bytes());
	}
	text
}

pub(crate) fn add_ring_tool(project: &Project) {
	let path = project.path("bin/ring");
	fs::write(&path, [header(), SETUP_THEN_EXIT.to_vec()].concat()).unwrap();
	fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}
