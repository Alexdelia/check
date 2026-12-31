use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use source::Pubspec;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resolution {
	pub is_flutter: bool,
	pub root: PathBuf,
}

#[must_use]
pub fn resolution_list(package_map: &BTreeMap<PathBuf, Pubspec>) -> Vec<Resolution> {
	let mut flutter_map: BTreeMap<&Path, bool> = BTreeMap::new();
	for (folder, package) in package_map {
		let is_flutter = flutter_map
			.entry(root_of(folder, package, package_map))
			.or_default();
		*is_flutter = *is_flutter || package.is_flutter;
	}
	flutter_map
		.into_iter()
		.map(|(root, is_flutter)| Resolution {
			is_flutter,
			root: root.to_path_buf(),
		})
		.collect()
}

fn root_of<'map>(
	folder: &'map Path,
	package: &Pubspec,
	package_map: &'map BTreeMap<PathBuf, Pubspec>,
) -> &'map Path {
	let mut root = folder;
	let mut is_member = package.is_member;
	while is_member {
		let Some((above, found)) = root
			.ancestors()
			.skip(1)
			.filter_map(|above| package_map.get_key_value(above))
			.find(|(_, found)| found.is_workspace)
		else {
			return root;
		};
		root = above;
		is_member = found.is_member;
	}
	root
}
