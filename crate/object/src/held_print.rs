use crate::number::{index, u32_at};
use crate::print::LONGEST;
use crate::{Aim, AtomTable, LinkedProgram, PlacedSection, Print};

impl LinkedProgram<'_> {
	fn aimed(&self, aim: &Aim, address: u64) -> Option<u64> {
		let field = address.checked_add(u64::from(aim.at))?;
		let written = u32_at(self.content(field)?, 0).ok()?.cast_signed();
		let base = if aim.is_relative { field } else { 0 };
		let target = base.wrapping_add_signed(i64::from(written));
		Some(target.wrapping_sub(aim.shift))
	}

	fn content(&self, address: u64) -> Option<&[u8]> {
		let section = self.section_at(address)?;
		let start = usize::try_from(address.checked_sub(section.address)?).ok()?;
		section.content.get(start..)
	}

	#[must_use]
	pub fn holds(&self, print: &Print, address: u64) -> bool {
		if print.is_blank {
			return self.is_blank(address, print.size);
		}
		print.length == 0
			|| self
				.content(address)
				.is_some_and(|content| print.is_at(content))
	}

	#[must_use]
	pub fn holds_what_it_aims_at(&self, table: &AtomTable, print: &Print, address: u64) -> bool {
		print.aim_list.iter().all(|aim| {
			self.aimed(aim, address)
				.zip(table.print(Some(aim.print)))
				.is_some_and(|(target, aimed)| self.holds(aimed, target))
		})
	}

	fn is_blank(&self, address: u64, size: u64) -> bool {
		if self.thread_gap.contains(&address) {
			return true;
		}
		let Some(section) = self.section_at(address) else {
			return false;
		};
		if section.content.is_empty() {
			return address < section.address.saturating_add(section.size);
		}
		let length = index(u32::try_from(size.min(LONGEST)).unwrap_or(u32::MAX));
		self.content(address)
			.and_then(|content| content.get(..length))
			.is_some_and(|content| content.iter().all(|byte| *byte == 0))
	}

	fn section_at(&self, address: u64) -> Option<&PlacedSection<'_>> {
		let after = self
			.section_list
			.partition_point(|section| section.address <= address);
		self.section_list.get(after.checked_sub(1)?)
	}
}
