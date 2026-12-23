use std::os::unix::ffi::OsStrExt as _;

use once::{Key, KeyEncoder};

use crate::binary_key::{KeyMaker, KeyPart};
use crate::binary_list::TestBinary;
use crate::test_end::{Halted, broken};
use crate::{TestMemory, TestRequest};

const DOMAIN: &str = "check-rust-last-part";
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Reason {
	CodeChanged,
	DataChanged,
	Forced,
	NotPassed,
	NotSeen,
	Passed,
	ProfileMissing,
	ProgramChanged,
}

#[derive(Clone, Debug)]
pub(crate) struct Choice<'run> {
	pub binary: &'run TestBinary,
	pub key: Key,
	pub reason: Reason,
}

impl Choice<'_> {
	pub(crate) fn is_selected(&self) -> bool {
		self.reason != Reason::Passed
	}
}

impl Reason {
	pub(crate) const fn text(self) -> &'static str {
		match self {
			Self::CodeChanged => "its code changed",
			Self::DataChanged => "a file it may read changed",
			Self::Forced => "forced",
			Self::NotPassed => "it has not passed yet",
			Self::NotSeen => "first run",
			Self::Passed => "it passed already",
			Self::ProfileMissing => "its stored coverage is gone",
			Self::ProgramChanged => "a program it starts changed",
		}
	}
}

pub(crate) fn choice_list<'run>(
	maker: &KeyMaker<'run>,
	memory: &dyn TestMemory,
) -> Halted<Vec<Choice<'run>>> {
	maker
		.binary_list
		.test_list
		.iter()
		.map(|binary| {
			let part = maker.part(binary).ok_or_else(|| {
				broken(
					format!("cargo metadata does not know {id}", id = binary.id),
					"",
				)
			})?;
			let key = maker.key(binary, &part);
			let earlier = earlier_part(maker.request, memory, binary, &part);
			Ok(Choice {
				binary,
				key,
				reason: reason(maker.request, memory, &key, change(earlier, &part)),
			})
		})
		.collect()
}

fn change(earlier: Option<KeyPart>, part: &KeyPart) -> Reason {
	match earlier {
		None => Reason::NotSeen,
		Some(found) if found.code != part.code => Reason::CodeChanged,
		Some(found) if found.program != part.program => Reason::ProgramChanged,
		Some(found) if found.input != part.input => Reason::DataChanged,
		Some(_) => Reason::NotPassed,
	}
}

fn earlier_part(
	request: &TestRequest<'_>,
	memory: &dyn TestMemory,
	binary: &TestBinary,
	part: &KeyPart,
) -> Option<KeyPart> {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_byte_list(request.target_dir.as_os_str().as_bytes());
	encoder.push_text(&binary.id);
	let name = encoder.key();
	let earlier = memory.memo(&name).as_deref().and_then(KeyPart::from_memo);
	if earlier != Some(*part) {
		let _: Option<()> = memory.set_memo(&name, &part.to_memo()).ok();
	}
	earlier
}

fn reason(request: &TestRequest<'_>, memory: &dyn TestMemory, key: &Key, change: Reason) -> Reason {
	if request.force {
		Reason::Forced
	} else if !memory.passed(key) {
		change
	} else if request.coverage.is_some() && memory.profile(key).is_none() {
		Reason::ProfileMissing
	} else {
		Reason::Passed
	}
}
