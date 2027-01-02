use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use serde::{Deserialize, Serialize};

use crate::recorded_part::RecordedPart;
use crate::state::{Fingerprint, State};
use crate::used_name::NameKind;
use crate::{Access, Place};

const DOMAIN: &str = "check environment part";
const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct EnvironmentPart(RecordedPart);

impl EnvironmentPart {
	pub fn changed_list(&self, place: &Place<'_>) -> io::Result<Vec<PathBuf>> {
		self.0
			.changed_list(place, &|_| true, usize::MAX)
			.map(|name_list| name_list.into_iter().map(|name| name.path).collect())
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.0.input_map.is_empty()
	}

	#[must_use]
	pub fn key(&self) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
		push_path(&mut encoder, &self.0.root);
		encoder.push_count(self.0.own_set.len());
		for own in &self.0.own_set {
			push_path(&mut encoder, own);
		}
		for (name, fingerprint) in &self.0.input_map {
			encoder.push_text(kind_text(name.kind));
			push_path(&mut encoder, &name.path);
			push_fingerprint(&mut encoder, fingerprint);
		}
		encoder.key()
	}

	pub(crate) const fn new(part: RecordedPart) -> Self {
		Self(part)
	}
}

const fn access_text(access: Access) -> &'static str {
	match access {
		Access::Absent => "absent",
		Access::List => "list",
		Access::Read => "read",
		Access::Stat => "stat",
	}
}

const fn kind_text(kind: NameKind) -> &'static str {
	match kind {
		NameKind::Address => "address",
		NameKind::Path => "path",
		NameKind::Program => "program",
		NameKind::Target => "target",
	}
}

fn push_fingerprint(encoder: &mut KeyEncoder, fingerprint: &Fingerprint) {
	encoder.push_text(access_text(fingerprint.access));
	encoder.push_count(fingerprint.link.iter().count());
	if let Some(link) = &fingerprint.link {
		push_path(encoder, link);
	}
	push_state(encoder, &fingerprint.state);
}

fn push_path(encoder: &mut KeyEncoder, path: &Path) {
	encoder.push_byte_list(path.as_os_str().as_bytes());
}

fn push_state(encoder: &mut KeyEncoder, state: &State) {
	match state {
		State::Absent => encoder.push_text("absent"),
		State::Content(id) => {
			encoder.push_text("content");
			encoder.push_text(id);
		}
		State::Folder => encoder.push_text("folder"),
		State::Link => encoder.push_text("link"),
		State::KnownListing(known) => {
			encoder.push_text("known listing");
			encoder.push_text(&known.to_string());
		}
		State::Listing(name_list) => {
			encoder.push_text("listing");
			encoder.push_text(&name_list.whole.to_string());
		}
		State::ProgramContent(execute, id) => {
			encoder.push_text("program content");
			encoder.push_text(&format!("{execute:o}"));
			encoder.push_text(id);
		}
		State::Refused => encoder.push_text("refused"),
		State::Repository(id) => {
			encoder.push_text("repository");
			encoder.push_text(id);
		}
		State::Special => encoder.push_text("special"),
		State::Store(target) => {
			encoder.push_text("store");
			push_path(encoder, &target.0);
		}
		State::Unreadable => encoder.push_text("unreadable"),
		State::UnreadableFile(stamp) => {
			encoder.push_text("unreadable file");
			encoder.push_text(&format!(
				"{number_list:?}",
				number_list = stamp.number_list()
			));
		}
		State::UnreadableFolder(execute) => {
			encoder.push_text("unreadable folder");
			encoder.push_text(&format!("{execute:o}"));
		}
	}
}
