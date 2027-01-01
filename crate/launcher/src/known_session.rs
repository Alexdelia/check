use crate::process_row::ProcessRow;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KnownSession {
	pub number: u32,
	pub start: u64,
}

impl KnownSession {
	#[must_use]
	pub fn is_over(&self, row_list: &[ProcessRow]) -> bool {
		let is_led = row_list
			.iter()
			.any(|row| row.number == self.number && row.start == self.start);
		!is_led && self.member_list(row_list).is_empty()
	}

	#[must_use]
	pub fn member_list<'row>(&self, row_list: &'row [ProcessRow]) -> Vec<&'row ProcessRow> {
		let is_of_somebody_else = row_list
			.iter()
			.any(|row| row.number == self.number && row.start != self.start);
		row_list
			.iter()
			.filter(|row| {
				!is_of_somebody_else && row.session == self.number && row.start >= self.start
			})
			.collect()
	}

	#[must_use]
	pub fn of(number: u32) -> Option<Self> {
		ProcessRow::of(number).map(|row| Self {
			number,
			start: row.start,
		})
	}
}
