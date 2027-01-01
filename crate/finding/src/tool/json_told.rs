use crate::Severity;

const CLEAR_RANK: u8 = 3;

#[derive(Clone, Debug, Default)]
pub(crate) struct Told {
	pub code: Option<String>,
	pub column: Option<u32>,
	pub is_failed: bool,
	pub line: Option<u32>,
	pub message: Option<(u8, String)>,
	pub severity: Option<Severity>,
}

impl Told {
	pub(crate) fn clear_message(&self, has_place: bool) -> Option<&(u8, String)> {
		self.message.as_ref().filter(|(rank, _)| {
			has_place || is_clear(*rank) || self.is_failed || is_bad(self.severity)
		})
	}
}

pub(crate) fn is_bad(severity: Option<Severity>) -> bool {
	severity.is_some_and(|known| known != Severity::Info)
}

pub(crate) const fn is_clear(rank: u8) -> bool {
	rank <= CLEAR_RANK
}
