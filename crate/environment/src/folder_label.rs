use std::path::Path;

const ROOT: &str = ".";

pub(crate) fn folder_label(folder: &Path, root: &Path) -> String {
	let below = folder.strip_prefix(root).unwrap_or(folder);
	if below.as_os_str().is_empty() {
		ROOT.to_owned()
	} else {
		below.display().to_string()
	}
}
