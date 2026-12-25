const UTF8_CONTINUATION: u8 = 0b1000_0000;
const UTF8_CONTINUATION_MASK: u8 = 0b1100_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Location {
	pub column: u32,
	pub line: u32,
}

#[derive(Debug)]
pub(crate) struct Locator<'content> {
	content: &'content [u8],
	location: Location,
	offset: usize,
}

impl<'content> Locator<'content> {
	pub(crate) fn locate(&mut self, offset: usize) -> Location {
		if offset < self.offset {
			*self = Self::new(self.content);
		}
		let end = offset.min(self.content.len());
		let passed = self.content.get(self.offset..end).unwrap_or_default();
		self.location = passed.iter().copied().fold(self.location, step);
		self.offset = end;
		self.location
	}

	pub(crate) const fn new(content: &'content [u8]) -> Self {
		Self {
			content,
			location: Location { column: 1, line: 1 },
			offset: 0,
		}
	}
}

const fn step(location: Location, byte: u8) -> Location {
	if byte == b'\n' {
		Location {
			column: 1,
			line: location.line.saturating_add(1),
		}
	} else if byte & UTF8_CONTINUATION_MASK == UTF8_CONTINUATION {
		location
	} else {
		Location {
			column: location.column.saturating_add(1),
			line: location.line,
		}
	}
}

pub(crate) fn column_after(prefix: &[u8]) -> u32 {
	Locator::new(prefix).locate(prefix.len()).column
}
