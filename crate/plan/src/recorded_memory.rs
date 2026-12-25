use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use trace::{Place, RecordedInput};
use tree::EntryKind;
use verdict::VerdictStore;
use workspace::View;

use crate::entry_text::entry_text;
use crate::part_draft::FORMAT_VERSION;
use crate::unrecorded_path::UnrecordedPath;

const DOMAIN: &str = "check recorded input";
const KEPT: usize = 8;

#[derive(Debug, Default)]
pub(crate) struct RecordedMemory {
	recorded_list: Vec<RecordedInput>,
}

impl RecordedMemory {
	pub(crate) fn holds(&self, view: &View<'_>, unrecorded: &UnrecordedPath) -> bool {
		with_place(view, unrecorded, |place| {
			self.recorded_list
				.iter()
				.rev()
				.any(|recorded| matches!(recorded.difference(place), Ok(None)))
		})
	}

	pub(crate) fn keep(
		store: &VerdictStore,
		identity: &Key,
		recorded: &RecordedInput,
		now: Timestamp,
	) -> io::Result<()> {
		store.store().push_record(
			&record_key(identity),
			&serde_json::to_vec(recorded)?,
			KEPT,
			now,
		)
	}

	pub(crate) fn read(store: &VerdictStore, identity: &Key) -> io::Result<Self> {
		let recorded_list = store
			.store()
			.record_list(&record_key(identity))?
			.iter()
			.filter_map(|byte_list| serde_json::from_slice(byte_list).ok())
			.collect();
		Ok(Self { recorded_list })
	}

	pub(crate) fn touches(&self, touched_set: &BTreeSet<PathBuf>) -> bool {
		self.recorded_list.is_empty()
			|| touched_set.iter().any(|path| {
				self.recorded_list
					.iter()
					.any(|recorded| recorded.touches(path))
			})
	}
}

pub(crate) fn with_place<Output>(
	view: &View<'_>,
	unrecorded: &UnrecordedPath,
	act: impl FnOnce(&Place<'_>) -> Output,
) -> Output {
	let tree = &view.listing.tree;
	act(&Place {
		ignored: &|path: &Path| unrecorded.covers(path),
		root: view.place,
		tracked: &|path: &Path| {
			tree.get(path)
				.filter(|entry| matches!(entry.kind, EntryKind::Executable | EntryKind::File))
				.map(entry_text)
		},
	})
}

fn record_key(identity: &Key) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
	encoder.push_key(identity);
	encoder.key()
}
