use crate::Digest;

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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Member {
	pub atom_end: u32,
	pub wanted_end: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartRole {
	Listed,
	Loose,
	Start,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Part {
	pub atom: u32,
	pub role: PartRole,
	pub section: u32,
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
	pub atom_list: Vec<Atom>,
	pub definition_list: Vec<Definition>,
	pub member_list: Vec<Member>,
	pub name_list: Vec<Digest>,
	pub part_list: Vec<Part>,
	pub sample_list: Vec<Sample>,
	pub target_end_list: Vec<u32>,
	pub target_list: Vec<Target>,
	pub text: Vec<u8>,
	pub text_end_list: Vec<u32>,
	pub wanted_list: Vec<u32>,
}

impl AtomTable {
	#[must_use]
	pub fn defined_by(&self, member: usize) -> &[Definition] {
		let end = |at: usize| self.member_list.get(at).map(|found| found.atom_end);
		let Some(last) = end(member) else {
			return if self.member_list.is_empty() {
				&self.definition_list
			} else {
				&[]
			};
		};
		let first = member.checked_sub(1).and_then(end).unwrap_or(0);
		let place = |atom: u32| {
			self.definition_list
				.partition_point(|definition| definition.atom < atom)
		};
		self.definition_list
			.get(place(first)..place(last))
			.unwrap_or(&[])
	}

	#[must_use]
	pub fn definition_of(&self, atom: u32) -> &[Definition] {
		let list = &self.definition_list;
		let start = list.partition_point(|definition| definition.atom < atom);
		let end = list.partition_point(|definition| definition.atom <= atom);
		list.get(start..end).unwrap_or(&[])
	}

	#[must_use]
	pub fn member_of(&self, atom: u32) -> usize {
		self.member_list
			.partition_point(|member| member.atom_end <= atom)
	}

	#[must_use]
	pub fn name(&self, name: u32) -> Option<Digest> {
		self.name_list.get(usize::try_from(name).ok()?).copied()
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

	#[must_use]
	pub fn wanted_by(&self, member: usize) -> &[u32] {
		if self.member_list.is_empty() {
			return &self.wanted_list;
		}
		let end = |at: usize| usize::try_from(self.member_list.get(at)?.wanted_end).ok();
		let start = member.checked_sub(1).map_or(Some(0), end);
		start
			.zip(end(member))
			.and_then(|(first, last)| self.wanted_list.get(first..last))
			.unwrap_or(&[])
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
