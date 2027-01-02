use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::{Annex, Place};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectRoot {
	annex: Annex,
	given: PathBuf,
	real: PathBuf,
}

impl ProjectRoot {
	#[must_use]
	pub fn name(&self, absolute: &Path) -> PathBuf {
		absolute
			.strip_prefix(&self.given)
			.or_else(|_| absolute.strip_prefix(&self.real))
			.ok()
			.filter(|inside| !leaves_its_start(inside))
			.or_else(|| self.annex.name(absolute))
			.unwrap_or(absolute)
			.to_path_buf()
	}

	#[must_use]
	pub fn new(root: &Path) -> Self {
		Self {
			annex: Annex::default(),
			given: root.to_path_buf(),
			real: fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()),
		}
	}

	pub(crate) fn of(place: &Place<'_>) -> Self {
		Self::new(place.root).with_annex(place.annex.cloned().unwrap_or_default())
	}

	pub(crate) fn origin(&self) -> &Path {
		if self.annex.origin.as_os_str().is_empty() {
			&self.real
		} else {
			&self.annex.origin
		}
	}

	#[must_use]
	pub fn path(&self, name: &Path) -> PathBuf {
		if self.annex.holds(name) {
			return below(&self.annex.origin, name);
		}
		below(&self.given, name)
	}

	pub(crate) fn real(&self) -> &Path {
		&self.real
	}

	#[must_use]
	pub fn with_annex(self, annex: Annex) -> Self {
		Self { annex, ..self }
	}
}

pub(crate) fn below(folder: &Path, name: &Path) -> PathBuf {
	if name.as_os_str().is_empty() {
		folder.to_path_buf()
	} else {
		folder.join(name)
	}
}

fn leaves_its_start(relative: &Path) -> bool {
	relative
		.components()
		.try_fold(0_usize, |depth, component| match component {
			Component::ParentDir => depth.checked_sub(1),
			Component::Normal(_) => depth.checked_add(1),
			Component::CurDir | Component::Prefix(_) | Component::RootDir => Some(depth),
		})
		.is_none()
}
