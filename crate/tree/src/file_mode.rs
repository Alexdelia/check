use crate::{EntryKind, Git};

const IGNORED: &[u8] = b"false";
const QUESTION: [&str; 4] = ["config", "--type=bool", "--get", "core.fileMode"];

impl Git<'_> {
	pub(crate) fn kind_by_mode(&self, found: EntryKind, tracked: Option<EntryKind>) -> EntryKind {
		let is_undisputed = tracked.unwrap_or(EntryKind::File) == found || !found.is_regular();
		if is_undisputed || self.trusts_file_mode() {
			found
		} else if tracked == Some(EntryKind::Executable) {
			EntryKind::Executable
		} else {
			EntryKind::File
		}
	}

	fn trusts_file_mode(&self) -> bool {
		*self.trusts_file_mode.get_or_init(|| {
			self.answer(&self.plain_call(&QUESTION))
				.ok()
				.flatten()
				.is_none_or(|captured| captured.stdout.trim_ascii() != IGNORED)
		})
	}
}
