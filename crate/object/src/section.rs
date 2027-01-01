const ALLOCATED_FLAG: u64 = 0x2;
const EXECUTABLE_FLAG: u64 = 0x4;
const FIXED_PREFIX: &[u8] = b".data.rel.ro";
const GROUP_FLAG: u64 = 0x200;
const MEANING_FLAG_SET: u64 = 0x407;
const MERGE_FLAG: u64 = 0x10;
pub(crate) const NO_BYTE_KIND: u32 = 8;
const START_KIND_LIST: [u32; 3] = [14, 15, 16];
const START_NAME_LIST: [&[u8]; 2] = [b".fini", b".init"];
const START_PREFIX_LIST: [&[u8]; 5] = [
	b".ctors",
	b".dtors",
	b".fini_array",
	b".init_array",
	b".preinit_array",
];
const STRING_FLAG: u64 = 0x20;
const THREAD_FLAG: u64 = 0x400;
const UNCOUNTED_PREFIX_LIST: [&[u8]; 3] = [b".rodata.__llvm_profile_", b"__llvm_", b"__sancov_"];
const UNWIND_NAME: &[u8] = b".eh_frame";
const WRITABLE_FLAG: u64 = 0x1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SectionRole {
	Listed,
	Normal,
	Start,
	Uncounted,
	Unread,
	Unwind,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Section<'content> {
	pub align: u64,
	pub content: &'content [u8],
	pub entry_size: u64,
	pub flag_set: u64,
	pub kind: u32,
	pub name: &'content [u8],
	pub size: u64,
}

impl Section<'_> {
	pub(crate) const fn has_string(&self) -> bool {
		self.flag_set & STRING_FLAG != 0
	}

	pub(crate) fn holds_start_pointer(&self) -> bool {
		self.role() == SectionRole::Start && !START_NAME_LIST.contains(&self.name)
	}

	pub(crate) const fn is_allocated(&self) -> bool {
		self.flag_set & ALLOCATED_FLAG != 0
	}

	pub(crate) const fn is_blank(&self) -> bool {
		self.kind == NO_BYTE_KIND
	}

	pub(crate) const fn is_code(&self) -> bool {
		self.flag_set & EXECUTABLE_FLAG != 0
	}

	pub(crate) const fn is_grouped(&self) -> bool {
		self.flag_set & GROUP_FLAG != 0
	}

	pub(crate) const fn is_merged(&self) -> bool {
		self.flag_set & MERGE_FLAG != 0 && self.entry_size > 0
	}

	pub(crate) const fn is_of_thread(&self) -> bool {
		self.flag_set & THREAD_FLAG != 0
	}

	pub(crate) fn is_variable(&self) -> bool {
		self.flag_set & WRITABLE_FLAG != 0
			&& self.role() != SectionRole::Start
			&& !self.name.starts_with(FIXED_PREFIX)
	}

	pub(crate) const fn meaning(&self) -> u64 {
		self.flag_set & MEANING_FLAG_SET
	}

	pub(crate) fn role(&self) -> SectionRole {
		if self.name == UNWIND_NAME {
			SectionRole::Unwind
		} else if has_prefix(self.name, &UNCOUNTED_PREFIX_LIST) {
			SectionRole::Uncounted
		} else if !self.is_allocated() {
			SectionRole::Unread
		} else if START_KIND_LIST.contains(&self.kind)
			|| START_NAME_LIST.contains(&self.name)
			|| has_prefix(self.name, &START_PREFIX_LIST)
		{
			SectionRole::Start
		} else if is_identifier(self.name) {
			SectionRole::Listed
		} else {
			SectionRole::Normal
		}
	}

	pub(crate) fn stays_whole(&self) -> bool {
		self.role() == SectionRole::Normal
			&& !self.content.is_empty()
			&& !self.is_merged()
			&& !self.is_of_thread()
	}
}

fn has_prefix(name: &[u8], prefix_list: &[&[u8]]) -> bool {
	prefix_list.iter().any(|prefix| name.starts_with(prefix))
}

fn is_identifier(name: &[u8]) -> bool {
	name.first().is_some_and(|first| !first.is_ascii_digit())
		&& name
			.iter()
			.all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}
