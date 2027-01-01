use std::collections::BTreeMap;
use std::path::Path;

use rustix::fs::statfs;

use crate::listed_file::ListedFile;

const BCACHEFS: u64 = 0xca45_1a4e;
const BTRFS: u64 = 0x9123_683e;
const EXT: u64 = 0xef53;
const F2FS: u64 = 0xf2f5_2010;
const OVERLAYFS: u64 = 0x794c_7630;
const TMPFS: u64 = 0x0102_1994;
const XFS: u64 = 0x5846_5342;
const ZFS: u64 = 0x2fc1_2fc1;
const LOCAL_LIST: [u64; 8] = [BCACHEFS, BTRFS, EXT, F2FS, OVERLAYFS, TMPFS, XFS, ZFS];

pub(crate) type IsLocal<'probe> = &'probe (dyn Fn(&Path) -> bool + Sync);

#[derive(Debug, Default)]
pub(crate) struct DeviceMap {
	is_local_map: BTreeMap<u64, bool>,
}

impl DeviceMap {
	pub(crate) fn holds(&self, place: &Path, device: u64, is_local: IsLocal<'_>) -> bool {
		self.is_local_map
			.get(&device)
			.copied()
			.unwrap_or_else(|| is_local(place))
	}

	pub(crate) fn is_all_local(&self) -> bool {
		self.is_local_map.values().all(|is_local| *is_local)
	}

	pub(crate) fn is_local(&self, device: u64) -> bool {
		self.is_local_map.get(&device).copied().unwrap_or_default()
	}

	pub(crate) fn learn(&mut self, root: &Path, file_list: &[ListedFile], is_local: IsLocal<'_>) {
		let mut last = None;
		for file in file_list {
			let device = file.sight.map(|seen| seen.device);
			if last != device {
				last = device;
				self.learn_1(&root.join(&file.path), device, is_local);
			}
		}
	}

	pub(crate) fn learn_1(&mut self, place: &Path, device: Option<u64>, is_local: IsLocal<'_>) {
		if let Some(known) = device {
			let _: &mut bool = self
				.is_local_map
				.entry(known)
				.or_insert_with(|| is_local(place));
		}
	}
}

pub(crate) fn is_on_local_file_system(place: &Path) -> bool {
	let folder = if place.is_symlink() {
		place.parent().unwrap_or(place)
	} else {
		place
	};
	statfs(folder)
		.is_ok_and(|found| u64::try_from(found.f_type).is_ok_and(|kind| LOCAL_LIST.contains(&kind)))
}
