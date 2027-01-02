use crate::Unreadable;
use crate::elf::RawSection;
use crate::number::u64_at;
use crate::relocation::ENTRY_SIZE;
use crate::start_slot::RELOCATION_KIND;

pub(crate) fn relocated_list(raw_list: &[RawSection<'_>]) -> Result<Vec<u64>, Unreadable> {
	let mut found = raw_list
		.iter()
		.filter(|raw| raw.section.is_allocated() && raw.section.kind == RELOCATION_KIND)
		.flat_map(|raw| raw.section.content.as_chunks::<ENTRY_SIZE>().0)
		.map(|entry| u64_at(entry, 0))
		.collect::<Result<Vec<u64>, _>>()?;
	found.sort_unstable();
	Ok(found)
}
