use tree::Stamp;

const HEX_RADIX: u32 = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct KnownContent {
	pub content: u128,
	pub day: u32,
	pub stamp: Stamp,
}

impl KnownContent {
	pub(crate) fn new(content: &str, day: u32, stamp: Stamp) -> Option<Self> {
		let number = u128::from_str_radix(content, HEX_RADIX).ok()?;
		Some(Self {
			content: number,
			day,
			stamp,
		})
	}

	pub(crate) fn text(&self) -> String {
		format!("{content:032x}", content = self.content)
	}
}
