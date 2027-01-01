use object::{AtomTable, Print};

#[derive(Clone, Copy, Debug)]
pub(crate) struct TablePrint<'table> {
	pub print: &'table Print,
	pub table: &'table AtomTable,
}

impl<'table> TablePrint<'table> {
	pub(crate) fn new(table: &'table AtomTable, print: Option<u32>) -> Option<Self> {
		table.print(print).map(|known| Self {
			print: known,
			table,
		})
	}
}
