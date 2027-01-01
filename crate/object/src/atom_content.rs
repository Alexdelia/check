use crate::elf::Elf;
use crate::layout::{Extent, Layout, content, extent_size};
use crate::number::index;
use crate::reference::{Reference, ReferenceTable, ReferenceTarget, is_record};
use crate::{Digest, Encoder};

const ABSOLUTE_TAG: u8 = 0;
const KNOWN_TAG: u8 = 1;
const LATER_TAG: u8 = 2;
const OWN_TAG: u8 = 3;
const RECORD_TAG: u8 = 4;
const UNCOUNTED_TAG: u8 = 5;
const UNREAD_TAG: u8 = 6;
const WEAK_NAME_TAG: u8 = 7;

const ABSOLUTE_EXTENT: u8 = 0;
const COMMON_EXTENT: u8 = 1;
const RECORD_EXTENT: u8 = 2;
const SECTION_EXTENT: u8 = 3;

pub(crate) struct AtomContent<'elf> {
	pub elf: &'elf Elf<'elf>,
	pub identity_list: &'elf [Option<Digest>],
	pub known_list: Vec<Option<Digest>>,
	pub layout: &'elf Layout,
	pub open_list: &'elf [bool],
	pub table: &'elf ReferenceTable,
}

impl AtomContent<'_> {
	pub(crate) fn digest(
		&self,
		encoder: &mut Encoder,
		atom: usize,
		has_content: bool,
	) -> (Digest, Vec<ReferenceTarget>) {
		let mut later_list = Vec::new();
		encoder.restart("atom");
		self.push_atom(encoder, &mut later_list, atom, has_content);
		(encoder.digest(), later_list)
	}

	fn push_atom(
		&self,
		encoder: &mut Encoder,
		later_list: &mut Vec<ReferenceTarget>,
		atom: usize,
		has_content: bool,
	) {
		let Some(extent) = self.layout.extent_list.get(atom) else {
			return;
		};
		self.push_header(encoder, extent);
		if let Some(identity) = self.identity_list.get(atom).copied().flatten() {
			encoder.push_digest(identity);
		}
		if has_content {
			encoder.push_byte_list(content(self.elf, extent));
		}
		let reference_list = self.table.list(atom);
		encoder.push_count(reference_list.len());
		let is_open = self.open_list.get(atom) == Some(&true);
		for reference in reference_list {
			self.push_reference(encoder, later_list, atom, is_open, reference);
		}
	}

	fn push_header(&self, encoder: &mut Encoder, extent: &Extent) {
		encoder.push_number(extent_size(extent));
		match *extent {
			Extent::Absolute(value) => {
				encoder.push_tag(ABSOLUTE_EXTENT);
				encoder.push_number(value);
			}
			Extent::Common(common) => {
				encoder.push_tag(COMMON_EXTENT);
				encoder.push_number(common.align);
			}
			Extent::Record(_) => encoder.push_tag(RECORD_EXTENT),
			Extent::Section(span) => {
				encoder.push_tag(SECTION_EXTENT);
				if let Some(found) = self.elf.section_list.get(span.section) {
					encoder.push_number(if found.is_merged() {
						found.entry_size
					} else {
						found.align
					});
					encoder.push_number(found.meaning());
				}
			}
		}
	}

	fn push_reference(
		&self,
		encoder: &mut Encoder,
		later_list: &mut Vec<ReferenceTarget>,
		atom: usize,
		is_open: bool,
		reference: &Reference,
	) {
		encoder.push_number(reference.offset);
		encoder.push_number(u64::from(reference.kind));
		encoder.push_number(reference.addend);
		encoder.push_tag(u8::from(reference.is_indirect));
		match reference.target {
			ReferenceTarget::Absolute(value) => {
				encoder.push_tag(ABSOLUTE_TAG);
				encoder.push_number(value);
			}
			ReferenceTarget::Atom(target) => {
				let found = index(target);
				let known = self.known_list.get(found).copied().flatten();
				if found == atom {
					encoder.push_tag(OWN_TAG);
				} else if is_record(reference) {
					encoder.push_tag(RECORD_TAG);
					self.push_atom(encoder, later_list, found, true);
				} else if let Some(digest) = known.filter(|_| !is_open) {
					encoder.push_tag(KNOWN_TAG);
					encoder.push_digest(digest);
				} else {
					encoder.push_tag(LATER_TAG);
					later_list.push(reference.target);
				}
			}
			ReferenceTarget::Name(_) => {
				encoder.push_tag(LATER_TAG);
				later_list.push(reference.target);
			}
			ReferenceTarget::Uncounted => encoder.push_tag(UNCOUNTED_TAG),
			ReferenceTarget::Unread => encoder.push_tag(UNREAD_TAG),
			ReferenceTarget::WeakName(_) => {
				encoder.push_tag(WEAK_NAME_TAG);
				later_list.push(reference.target);
			}
		}
	}
}
