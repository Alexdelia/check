use crate::{Digest, Print};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Anchor {
	pub file: Option<Digest>,
	pub name: Option<u32>,
	pub offset: u64,
	pub part: u32,
	pub print: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Atom {
	pub is_flagged: bool,
	pub is_harness: bool,
	pub kind: AtomKind,
	pub own: Digest,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AtomKind {
	Code,
	#[default]
	Data,
	Unwind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Binding {
	Local,
	Strong,
	Weak,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Definition {
	pub atom: u32,
	pub binding: Binding,
	pub is_indirect: bool,
	pub name: u32,
	pub offset: u64,
	pub print: Option<u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartRole {
	Listed,
	Start,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Part {
	pub align: u64,
	pub atom: u32,
	pub role: PartRole,
	pub section: u32,
	pub size: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sample {
	pub atom: u32,
	pub content: Vec<u8>,
	pub rest: Digest,
	pub text_list: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
	Atom(u32),
	Name(u32),
	WeakName(u32),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AtomTable {
	pub anchor_list: Vec<Anchor>,
	pub atom_list: Vec<Atom>,
	pub definition_list: Vec<Definition>,
	pub is_archive: bool,
	pub name_list: Vec<Digest>,
	pub part_list: Vec<Part>,
	pub print_list: Vec<Print>,
	pub sample_list: Vec<Sample>,
	pub target_end_list: Vec<u32>,
	pub target_list: Vec<Target>,
	pub text: Vec<u8>,
	pub text_end_list: Vec<u32>,
}

impl AtomTable {
	#[must_use]
	pub fn definition_of(&self, atom: u32) -> &[Definition] {
		let list = &self.definition_list;
		let start = list.partition_point(|definition| definition.atom < atom);
		let end = list.partition_point(|definition| definition.atom <= atom);
		list.get(start..end).unwrap_or(&[])
	}

	#[must_use]
	pub fn name(&self, name: u32) -> Option<Digest> {
		self.name_list.get(usize::try_from(name).ok()?).copied()
	}

	#[must_use]
	pub fn print(&self, print: Option<u32>) -> Option<&Print> {
		self.print_list.get(usize::try_from(print?).ok()?)
	}

	#[must_use]
	pub fn sample(&self, atom: u32) -> Option<&Sample> {
		let place = self
			.sample_list
			.partition_point(|sample| sample.atom < atom);
		self.sample_list
			.get(place)
			.filter(|sample| sample.atom == atom)
	}

	#[must_use]
	pub fn target_list(&self, atom: u32) -> &[Target] {
		between(&self.target_end_list, &self.target_list, atom)
	}

	#[must_use]
	pub fn text(&self, name: u32) -> &[u8] {
		between(&self.text_end_list, &self.text, name)
	}
}

fn between<'list, Item>(end_list: &[u32], list: &'list [Item], position: u32) -> &'list [Item] {
	let place = |at: u32| {
		let end = end_list.get(usize::try_from(at).ok()?)?;
		usize::try_from(*end).ok()
	};
	let start = position.checked_sub(1).map_or(Some(0), place);
	start
		.zip(place(position))
		.and_then(|(first, end)| list.get(first..end))
		.unwrap_or(&[])
}
