use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::unread_state::is_missing;
use crate::{Access, Trace};

pub(crate) fn known_trace(path_list: &[(PathBuf, Access)], root: &Path) -> Trace {
	let mut access_map: BTreeMap<PathBuf, Access> = BTreeMap::new();
	for (name, wanted) in path_list {
		let path = root.join(name);
		let is_absent = fs::metadata(&path).is_err_and(|error| is_missing(&error));
		let access = if is_absent { Access::Absent } else { *wanted };
		let strongest = access_map
			.get(&path)
			.map_or(access, |known| known.stronger(access));
		let _: Option<Access> = access_map.insert(path, strongest);
	}
	Trace {
		access_map,
		..Trace::default()
	}
}
