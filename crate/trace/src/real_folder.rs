use std::collections::BTreeSet;
use std::ops::Bound;

use crate::byte_path::{SEPARATOR, parent};

const PARENT_STEP: &[u8] = b"/..";

#[derive(Clone, Debug, Default)]
pub(crate) struct RealFolderSet {
	known_set: BTreeSet<Vec<u8>>,
}

impl RealFolderSet {
	fn contains(&self, folder: &[u8]) -> bool {
		let inside = [folder, b"/"].concat();
		folder.is_empty()
			|| self.known_set.contains(folder)
			|| self
				.known_set
				.range::<[u8], _>((Bound::Included(inside.as_slice()), Bound::Unbounded))
				.next()
				.is_some_and(|known| known.starts_with(&inside))
	}

	pub(crate) fn forget(&mut self, folder: &[u8]) {
		let inside = [folder, b"/"].concat();
		self.known_set
			.retain(|known| known != folder && !known.starts_with(&inside));
	}

	pub(crate) fn know(&mut self, folder: &[u8]) {
		if !folder.is_empty() && !self.known_set.contains(folder) {
			let _: bool = self.known_set.insert(folder.to_vec());
		}
	}

	pub(crate) fn merge(&mut self, other: Self) {
		self.known_set.extend(other.known_set);
	}

	pub(crate) fn reduced(&self, path: Vec<u8>) -> Vec<u8> {
		let mut current = path;
		while let Some((folder, rest)) = around_parent_step(&current) {
			if !self.contains(folder) {
				break;
			}
			current = [parent(folder), rest].concat();
		}
		if current.is_empty() {
			current.push(SEPARATOR);
		}
		current
	}
}

fn around_parent_step(path: &[u8]) -> Option<(&[u8], &[u8])> {
	path.windows(PARENT_STEP.len())
		.enumerate()
		.filter(|(_, window)| *window == PARENT_STEP)
		.find_map(|(at, _)| {
			let (folder, step) = path.split_at_checked(at)?;
			let rest = step.strip_prefix(PARENT_STEP)?;
			matches!(rest.first(), None | Some(&SEPARATOR)).then_some((folder, rest))
		})
}
