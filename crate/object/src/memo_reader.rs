use std::iter;

use crate::atom_table::{
	Anchor, Atom, AtomKind, Binding, Definition, Part, PartRole, Sample, Target,
};
use crate::{Aim, AimTarget, Digest, Hole, Print};

pub(crate) const CODE_BIT: u8 = 1;
pub(crate) const FLAGGED_BIT: u8 = 2;
pub(crate) const HARNESS_BIT: u8 = 4;
pub(crate) const INDIRECT_BIT: u8 = 4;
pub(crate) const NO_PLACE: u32 = u32::MAX;
pub(crate) const UNWIND_BIT: u8 = 8;

pub(crate) struct MemoReader<'memo> {
	pub rest: &'memo [u8],
}

impl<'memo> MemoReader<'memo> {
	pub(crate) fn aim(&mut self) -> Option<Aim> {
		Some(Aim {
			at: self.small()?,
			is_relative: self.tag()? != 0,
			shift: self.number()?,
			target: self.aim_target()?,
		})
	}

	fn aim_target(&mut self) -> Option<AimTarget> {
		let tag = self.tag()?;
		let place = self.small()?;
		match tag {
			0 => Some(AimTarget::Name(place)),
			1 => Some(AimTarget::Print(place)),
			_ => None,
		}
	}

	pub(crate) fn anchor(&mut self) -> Option<Anchor> {
		Some(Anchor {
			file: Some(self.digest()?).filter(|file| *file != Digest::default()),
			name: Some(self.small()?).filter(|name| *name != NO_PLACE),
			offset: self.number()?,
			part: self.small()?,
			print: Some(self.small()?).filter(|print| *print != NO_PLACE),
		})
	}

	pub(crate) fn array<const SIZE: usize>(&mut self) -> Option<[u8; SIZE]> {
		let (first, rest) = self.rest.split_first_chunk()?;
		self.rest = rest;
		Some(*first)
	}

	pub(crate) fn atom(&mut self) -> Option<Atom> {
		let bit_set = self.tag()?;
		Some(Atom {
			is_flagged: bit_set & FLAGGED_BIT != 0,
			is_harness: bit_set & HARNESS_BIT != 0,
			kind: match bit_set & (CODE_BIT | UNWIND_BIT) {
				0 => AtomKind::Data,
				CODE_BIT => AtomKind::Code,
				UNWIND_BIT => AtomKind::Unwind,
				_ => return None,
			},
			own: self.digest()?,
		})
	}

	pub(crate) fn byte_list(&mut self) -> Option<&'memo [u8]> {
		let size = usize::try_from(self.number()?).ok()?;
		let (first, rest) = self.rest.split_at_checked(size)?;
		self.rest = rest;
		Some(first)
	}

	pub(crate) fn definition(&mut self) -> Option<Definition> {
		let tag = self.tag()?;
		Some(Definition {
			binding: match tag & !INDIRECT_BIT {
				0 => Binding::Local,
				1 => Binding::Strong,
				2 => Binding::Weak,
				_ => return None,
			},
			is_indirect: tag & INDIRECT_BIT != 0,
			atom: self.small()?,
			name: self.small()?,
			offset: self.number()?,
			print: Some(self.small()?).filter(|print| *print != NO_PLACE),
		})
	}

	pub(crate) fn digest(&mut self) -> Option<Digest> {
		self.array().map(Digest::from_byte_array)
	}

	pub(crate) fn hole(&mut self) -> Option<Hole> {
		Some(Hole {
			end: self.small()?,
			start: self.small()?,
		})
	}

	pub(crate) fn list<Item>(
		&mut self,
		read: impl Fn(&mut Self) -> Option<Item>,
	) -> Option<Vec<Item>> {
		let count = usize::try_from(self.number()?)
			.ok()
			.filter(|count| *count <= self.rest.len())?;
		iter::repeat_with(|| read(self)).take(count).collect()
	}

	pub(crate) fn number(&mut self) -> Option<u64> {
		self.array().map(u64::from_le_bytes)
	}

	pub(crate) fn part(&mut self) -> Option<Part> {
		Some(Part {
			role: match self.tag()? {
				0 => PartRole::Listed,
				1 => PartRole::Start,
				_ => return None,
			},
			align: self.number()?,
			atom: self.small()?,
			section: self.small()?,
			size: self.number()?,
		})
	}

	pub(crate) fn print(&mut self) -> Option<Print> {
		Some(Print {
			aim_list: self.list(Self::aim)?,
			content: self.digest()?,
			hole_list: self.list(Self::hole)?,
			is_blank: self.tag()? != 0,
			length: self.small()?,
			size: self.number()?,
		})
	}

	pub(crate) fn sample(&mut self) -> Option<Sample> {
		Some(Sample {
			atom: self.small()?,
			content: self.byte_list()?.to_vec(),
			rest: self.digest()?,
			text_list: self
				.list(|reader| str::from_utf8(reader.byte_list()?).ok().map(str::to_owned))?,
		})
	}

	pub(crate) fn small(&mut self) -> Option<u32> {
		self.array().map(u32::from_le_bytes)
	}

	pub(crate) fn tag(&mut self) -> Option<u8> {
		self.array().map(|[tag]| tag)
	}

	pub(crate) fn target(&mut self) -> Option<Target> {
		let tag = self.tag()?;
		let place = self.small()?;
		Some(match tag {
			0 => Target::Atom(place),
			1 => Target::Name(place),
			2 => Target::WeakName(place),
			_ => return None,
		})
	}
}
