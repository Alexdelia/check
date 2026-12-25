use std::fs;
use std::path::Path;
use std::str;

use once::{ContentHash, Key, KeyEncoder};

use crate::TestRequest;
use crate::binary_list::{BinaryList, TestBinary};
use crate::input_digest::InputDigest;
use crate::object_hash_map::ObjectHashMap;
use crate::workspace::{Package, Workspace};

const DOMAIN: &str = "check-rust-binary";
const PART_COUNT: usize = 3;
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct KeyPart {
	pub code: Key,
	pub input: Key,
	pub program: Key,
}

#[derive(Debug)]
pub(crate) struct KeyMaker<'run> {
	pub binary_list: &'run BinaryList,
	pub hash_map: &'run ObjectHashMap,
	pub input: InputDigest,
	pub request: &'run TestRequest<'run>,
	pub setting: Key,
	pub workspace: &'run Workspace,
}

impl KeyMaker<'_> {
	pub(crate) fn key(&self, binary: &TestBinary, part: &KeyPart) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_key(&self.setting);
		encoder.push_text(&binary.id);
		for key in part.list() {
			encoder.push_key(&key);
		}
		encoder.key()
	}

	pub(crate) fn part(&self, binary: &TestBinary) -> Option<KeyPart> {
		let package = self.workspace.package(&binary.package)?;
		Some(KeyPart {
			code: self.hash_map.get(&binary.path)?.code,
			input: self.input.key(self.workspace, package),
			program: self.program_key(binary, package)?,
		})
	}

	fn program_key(&self, binary: &TestBinary, package: &Package) -> Option<Key> {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		let dependency_list = self.workspace.dependency_closure(package);
		for program in self.binary_list.used_program_list(binary, &dependency_list) {
			let inside = program
				.path
				.strip_prefix(self.request.target_dir)
				.unwrap_or(&program.path);
			encoder.push_text(&inside.to_string_lossy());
			encoder.push_key(&self.hash_map.get(&program.path)?.code);
		}
		Some(encoder.key())
	}
}

impl KeyPart {
	pub(crate) fn from_memo(memo: &[u8]) -> Option<Self> {
		let key_list: Vec<Key> = str::from_utf8(memo)
			.ok()?
			.split(' ')
			.map(Key::parse)
			.collect::<Option<_>>()?;
		let [code, input, program] = <[Key; PART_COUNT]>::try_from(key_list).ok()?;
		Some(Self {
			code,
			input,
			program,
		})
	}

	const fn list(&self) -> [Key; PART_COUNT] {
		[self.code, self.input, self.program]
	}

	pub(crate) fn to_memo(self) -> Vec<u8> {
		self.list()
			.map(|key| key.to_string())
			.join(" ")
			.into_bytes()
	}
}

pub(crate) fn setting_key(request: &TestRequest<'_>) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_key(&request.identity);
	encoder.push_optional_text(request.profile);
	encoder.push_optional_text(request.config.map(content_text).as_deref());
	encoder.key()
}

fn content_text(path: &Path) -> String {
	fs::read(path).map_or_else(
		|error| error.to_string(),
		|content| ContentHash::of(&content).to_string(),
	)
}
