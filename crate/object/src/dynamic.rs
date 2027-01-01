use crate::Unreadable;
use crate::elf::RawSection;
use crate::number::{size, small, u64_at};
use crate::text_table::TextTable;

const DYNAMIC_KIND: u32 = 6;
const END_TAG: u64 = 0;
const ENTRY_SIZE: usize = 16;
const FOLDER_TAG_LIST: [u64; 2] = [15, 29];
const NEEDED_TAG: u64 = 1;
const OWN_NAME_TAG: u64 = 14;
const VALUE_AT: usize = 8;

#[derive(Default)]
pub(crate) struct Dynamic<'content> {
	pub folder_list: Vec<&'content [u8]>,
	pub needed_list: Vec<&'content [u8]>,
	pub own_name: Option<&'content [u8]>,
}

pub(crate) fn dynamic<'content>(
	raw_list: &[RawSection<'content>],
	text: &mut TextTable,
) -> Result<Dynamic<'content>, Unreadable> {
	let mut found = Dynamic::default();
	for raw in raw_list
		.iter()
		.filter(|raw| raw.section.kind == DYNAMIC_KIND)
	{
		let name_table = raw_list
			.get(raw.link)
			.ok_or(Unreadable::Broken)?
			.section
			.content;
		for entry in raw.section.content.as_chunks::<ENTRY_SIZE>().0 {
			let tag = u64_at(entry, 0)?;
			if tag == END_TAG {
				break;
			}
			if tag != NEEDED_TAG && tag != OWN_NAME_TAG && !FOLDER_TAG_LIST.contains(&tag) {
				continue;
			}
			let at = small(size(u64_at(entry, VALUE_AT)?)?)?;
			let name = text.name(name_table, at)?;
			match tag {
				NEEDED_TAG => found.needed_list.push(name),
				OWN_NAME_TAG => found.own_name = Some(name),
				_ => found.folder_list.push(name),
			}
		}
	}
	Ok(found)
}
