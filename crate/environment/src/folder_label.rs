use std::path::Path;

pub(crate) fn folder_label(folder: &Path, root: &Path) -> String {
	folder
		.strip_prefix(root)
		.unwrap_or(folder)
		.display()
		.to_string()
}
