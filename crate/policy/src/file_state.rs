use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::line_ending::LineEnding;
use crate::message_form::MessageForm;

const FIELD_END: u8 = 0;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FileState {
	pub disk_content: Option<String>,
	pub ending: Option<LineEnding>,
	pub is_executable: bool,
	pub lost_target: Option<PathBuf>,
	pub message: MessageForm,
	pub twin: Option<PathBuf>,
	pub was_link: bool,
}

impl FileState {
	#[must_use]
	pub fn digest(&self) -> Option<Vec<u8>> {
		if *self == Self::default() {
			return None;
		}
		let path_text = |path: &Option<PathBuf>| {
			path.as_ref().map_or_else(Vec::new, |found| {
				[b"=", found.as_os_str().as_bytes()].concat()
			})
		};
		let mut digest = Vec::new();
		for field in [
			self.disk_content
				.as_ref()
				.map_or_else(Vec::new, |hash| hash.as_bytes().to_vec()),
			self.ending
				.map_or_else(Vec::new, |ending| ending.name().as_bytes().to_vec()),
			vec![u8::from(self.is_executable).saturating_add(1)],
			path_text(&self.lost_target),
			self.message.digest(),
			path_text(&self.twin),
			vec![u8::from(self.was_link).saturating_add(1)],
		] {
			digest.extend(field);
			digest.push(FIELD_END);
		}
		Some(digest)
	}
}
