use std::ffi::OsStr;
use std::path::Path;

use crate::folder_label::folder_label;

const LIBRARY_LIST: [&str; 2] = ["dist-packages", "site-packages"];
const LIBRARY_PARENT: &str = "lib";
const METADATA_END: &str = ".dist-info";
const MODULE_END: &str = ".py";

#[must_use]
pub fn path_label(path: &Path, root: &Path, home: &Path) -> String {
	package_label(path, root, home).unwrap_or_else(|| place_label(path, root, home))
}

fn environment_folder(library: &Path) -> &Path {
	library
		.ancestors()
		.find(|folder| folder.file_name() == Some(OsStr::new(LIBRARY_PARENT)))
		.and_then(Path::parent)
		.unwrap_or(library)
}

fn package_label(path: &Path, root: &Path, home: &Path) -> Option<String> {
	let library = path.ancestors().skip(1).find(|folder| {
		folder
			.file_name()
			.is_some_and(|name| LIBRARY_LIST.iter().any(|known| name == *known))
	})?;
	let first = path.strip_prefix(library).ok()?.components().next()?;
	Some(format!(
		"{environment}: {name}",
		environment = place_label(environment_folder(library), root, home),
		name = package_name(&first.as_os_str().to_string_lossy())
	))
}

fn package_name(file: &str) -> String {
	let whole = file.strip_suffix(METADATA_END).map_or_else(
		|| file.strip_suffix(MODULE_END).unwrap_or(file),
		|named| named.split_once('-').map_or(named, |(name, _)| name),
	);
	whole.to_owned()
}

fn place_label(path: &Path, root: &Path, home: &Path) -> String {
	match path.strip_prefix(home) {
		Ok(below) if !path.starts_with(root) && home.is_absolute() => {
			format!("~/{below}", below = below.display())
		}
		_ => folder_label(path, root),
	}
}
