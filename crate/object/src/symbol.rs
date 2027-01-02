const FILE_KIND: u8 = 4;
const FUNCTION_KIND: u8 = 2;
const INDIRECT_KIND: u8 = 10;
const LOCAL_BINDING: u8 = 0;
const SECTION_KIND: u8 = 3;
const THREAD_KIND: u8 = 6;
const WEAK_BINDING: u8 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SymbolPlace {
	Absolute,
	Common,
	Section(usize),
	Undefined,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Symbol<'content> {
	pub binding: u8,
	pub is_hidden: bool,
	pub kind: u8,
	pub name: &'content [u8],
	pub place: SymbolPlace,
	pub size: u64,
	pub value: u64,
}

impl Symbol<'_> {
	pub(crate) fn is_defined(&self) -> bool {
		self.place != SymbolPlace::Undefined
	}

	pub(crate) const fn is_file(&self) -> bool {
		self.kind == FILE_KIND
	}

	pub(crate) const fn is_function(&self) -> bool {
		self.kind == FUNCTION_KIND
	}

	pub(crate) const fn is_indirect(&self) -> bool {
		self.kind == INDIRECT_KIND
	}

	pub(crate) const fn is_local(&self) -> bool {
		self.binding == LOCAL_BINDING
	}

	pub(crate) const fn is_of_thread(&self) -> bool {
		self.kind == THREAD_KIND
	}

	pub(crate) const fn is_section(&self) -> bool {
		self.kind == SECTION_KIND
	}

	pub(crate) const fn is_weak(&self) -> bool {
		self.binding == WEAK_BINDING
	}
}
