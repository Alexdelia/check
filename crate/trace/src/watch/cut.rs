use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use launcher::Extent;

use crate::byte_path::SEPARATOR;
use crate::watch::start_rule::StartRule;

#[derive(Clone, Default)]
pub struct Cut {
	pub document_folder: Option<PathBuf>,
	pub start_rule: Option<StartRule>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Division {
	pub cut: Option<Cut>,
	pub mark: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PartView {
	pub document_folder: Option<Vec<u8>>,
}

impl Debug for Cut {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Cut")
			.field("document_folder", &self.document_folder)
			.field("has_start_rule", &self.start_rule.is_some())
			.finish()
	}
}

impl PartView {
	pub(crate) fn document_name(&self, real: &[u8]) -> Option<Vec<u8>> {
		let folder = self.document_folder.as_ref()?;
		let name = real.strip_prefix(folder.as_slice())?.strip_prefix(b"/")?;
		(!name.contains(&SEPARATOR)).then(|| name.to_vec())
	}
}

impl Division {
	pub(crate) const fn extent(&self) -> Extent {
		if self.cut.is_some() {
			Extent::Divided
		} else if self.mark.is_some() {
			Extent::Marked
		} else {
			Extent::Usual
		}
	}

	pub(crate) const fn is_any(&self) -> bool {
		self.cut.is_some() || self.mark.is_some()
	}

	pub(crate) fn view(&self) -> Option<PartView> {
		self.cut.as_ref().map(|cut| PartView {
			document_folder: cut.document_folder.as_ref().map(|folder| {
				fs::canonicalize(folder)
					.unwrap_or_else(|_| folder.clone())
					.into_os_string()
					.into_vec()
			}),
		})
	}
}
