use crate::archive_member::add_member;
use crate::elf::MAGIC;
use crate::table_builder::TableBuilder;
use crate::{AtomTable, Unreadable, object_table};

const ARCHIVE_MAGIC: &[u8] = b"!<arch>\n";
const END_MARK: &[u8] = b"`\n";
const HEADER_SIZE: usize = 60;
const INDEX_NAME_LIST: [&[u8]; 3] = [b"/", b"//", b"/SYM64/"];
const LINK_TIME_MAGIC_LIST: [&[u8]; 2] = [b"BC\xc0\xde", b"\xde\xc0\x17\x0b"];
const METADATA_NAME: &[u8] = b"lib.rmeta/";
const NAME_SIZE: usize = 16;
const SIZE_AT: usize = 48;
const SIZE_END: usize = 58;
const THIN_MAGIC: &[u8] = b"!<thin>\n";

struct Member<'content> {
	content: &'content [u8],
	name: &'content [u8],
}

pub fn archive_table(content: &[u8]) -> Result<AtomTable, Unreadable> {
	let mut builder = TableBuilder::default();
	builder.table.is_archive = true;
	for member in member_list(content)? {
		if member.content.starts_with(MAGIC) {
			add_member(&mut builder, &object_table(member.content)?)?;
		} else if LINK_TIME_MAGIC_LIST
			.iter()
			.any(|magic| member.content.starts_with(magic))
		{
			return Err(Unreadable::LinkTimeCode);
		} else {
			skipped(&member)?;
		}
	}
	Ok(builder.table)
}

fn skipped(member: &Member<'_>) -> Result<(), Unreadable> {
	if INDEX_NAME_LIST.contains(&member.name) || member.name == METADATA_NAME {
		Ok(())
	} else {
		Err(Unreadable::NotElf)
	}
}

fn member_list(content: &[u8]) -> Result<Vec<Member<'_>>, Unreadable> {
	if content.starts_with(THIN_MAGIC) {
		return Err(Unreadable::ThinArchive);
	}
	let mut rest = content
		.strip_prefix(ARCHIVE_MAGIC)
		.ok_or(Unreadable::NotElf)?;
	let mut found = Vec::new();
	while !rest.is_empty() {
		let (header, body) = rest
			.split_at_checked(HEADER_SIZE)
			.ok_or(Unreadable::Broken)?;
		if !header.ends_with(END_MARK) {
			return Err(Unreadable::Broken);
		}
		let size: usize = header
			.get(SIZE_AT..SIZE_END)
			.and_then(|text| str::from_utf8(text).ok()?.trim_end().parse().ok())
			.ok_or(Unreadable::Broken)?;
		let (member, after) = body.split_at_checked(size).ok_or(Unreadable::Broken)?;
		let name = header.get(..NAME_SIZE).unwrap_or(header).trim_ascii_end();
		found.push(Member {
			content: member,
			name,
		});
		rest = if size.is_multiple_of(2) {
			after
		} else {
			after.get(1..).unwrap_or(&[])
		};
	}
	Ok(found)
}
