use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use once::ContentHash;

use crate::execute_bit::ALL;
use crate::listing::{NameRole, known_hash};
use crate::state::{Fingerprint, State};
use crate::survey::Survey;
use crate::used_name::{NameKind, UsedName};
use crate::{Access, Judged, JudgedKind};

impl Survey<'_> {
	pub(crate) fn judged(
		&self,
		name: &UsedName,
		access: Access,
		own_set: &BTreeSet<PathBuf>,
	) -> Option<Fingerprint> {
		if name.kind != NameKind::Path || name.path.is_absolute() {
			return None;
		}
		let judged = self.judged_tree()?;
		let state = match judged.0(&name.path, access) {
			Judged::Absent => State::Absent,
			Judged::AsFound => return None,
			Judged::File { id, is_executable } => {
				if is_executable {
					State::ProgramContent(ALL, id)
				} else {
					State::Content(id)
				}
			}
			Judged::Folder(entry_list) if matches!(access, Access::Absent | Access::List) => {
				State::KnownListing(self.known_entry_hash(&name.path, own_set, entry_list))
			}
			Judged::Folder(_) => State::Folder,
			Judged::Other => State::Special,
		};
		Some(Fingerprint::new(access, state))
	}

	fn known_entry_hash(
		&self,
		folder: &Path,
		own_set: &BTreeSet<PathBuf>,
		entry_list: Vec<(OsString, JudgedKind)>,
	) -> ContentHash {
		let absolute = self.root().path(folder);
		known_hash(
			entry_list
				.into_iter()
				.filter(|(entry, _)| !own_set.contains(&folder.join(entry)))
				.filter(|(entry, _)| self.name_role(&[absolute.join(entry)]) == NameRole::Known),
		)
	}
}
