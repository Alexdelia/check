use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::{ContentHash, Key, KeyEncoder};
use policy::FileState;
use tree::EntryKind;

use crate::check_survey::CheckSurvey;
use crate::linked_value::LinkedValue;
use crate::part_draft::FORMAT_VERSION;
use crate::survey::SurveyedFile;

const DOMAIN: &str = "check unit";
const FILE: &str = "file";
const IGNORED: &str = "ignored";
const MESSAGE: &str = "message";
const UNTRACKED: &str = "untracked";
const WHOLE: &str = "whole";

#[derive(Debug)]
pub(crate) struct UnitKey {
	encoder: KeyEncoder,
}

impl UnitKey {
	pub(crate) fn file(
		&self,
		survey: &CheckSurvey<'_>,
		position: usize,
		file: &SurveyedFile<'_>,
		state: &FileState,
	) -> Key {
		let mut encoder = self.encoder.clone();
		encoder.push_text(FILE);
		push_file(&mut encoder, survey.link, position, file);
		push_state(&mut encoder, state);
		encoder.key()
	}

	pub(crate) fn message(&self, content: &[u8], state: &FileState) -> Key {
		let mut encoder = self.encoder.clone();
		encoder.push_text(MESSAGE);
		encoder.push_text(&ContentHash::of(content).to_string());
		push_state(&mut encoder, state);
		encoder.key()
	}

	pub(crate) fn new(identity: &Key) -> Self {
		let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
		encoder.push_key(identity);
		Self { encoder }
	}

	pub(crate) fn whole(&self, survey: &CheckSurvey<'_>, folder: Option<&Path>) -> Key {
		let mut encoder = self.encoder.clone();
		encoder.push_text(WHOLE);
		encoder.push_count(usize::from(folder.is_some()));
		encoder.push_byte_list(folder.map_or(&[], |path| path.as_os_str().as_bytes()));
		let is_read =
			|path: &Path| folder.is_none_or(|unit_folder| survey.folder_reads(unit_folder, path));
		for position in &survey.position_list {
			if let Some(file) = survey.file(*position)
				&& is_read(file.path)
			{
				push_file(&mut encoder, survey.link, *position, file);
			}
		}
		encoder.push_text(IGNORED);
		for (path, text) in &survey.literal_map {
			if is_read(path) {
				encoder.push_byte_list(path.as_os_str().as_bytes());
				encoder.push_text(text);
			}
		}
		if survey.tracks_nothing_unseen() {
			encoder.push_text(UNTRACKED);
			for path in &survey.survey.view.listing.untracked_set {
				if is_read(path) && survey.reads(path) {
					encoder.push_byte_list(path.as_os_str().as_bytes());
				}
			}
		}
		encoder.key()
	}
}

pub(crate) const fn kind_number(kind: EntryKind) -> usize {
	match kind {
		EntryKind::Executable => 0,
		EntryKind::File => 1,
		EntryKind::Submodule => 2,
		EntryKind::Symlink => 3,
	}
}

pub(crate) fn push_file(
	encoder: &mut KeyEncoder,
	link: &LinkedValue,
	position: usize,
	file: &SurveyedFile<'_>,
) {
	encoder.push_byte_list(file.path.as_os_str().as_bytes());
	encoder.push_count(kind_number(file.entry.kind));
	encoder.push_byte_list(file.entry.id.as_bytes());
	encoder.push_optional_text(link.text(position));
}

fn push_state(encoder: &mut KeyEncoder, state: &FileState) {
	if let Some(digest) = state.digest() {
		encoder.push_byte_list(&digest);
	}
}
