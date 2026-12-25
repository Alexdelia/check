use std::path::Path;

pub(crate) fn file_name(path: &Path) -> &[u8] {
	path.file_name().unwrap_or_default().as_encoded_bytes()
}

pub(crate) fn has_suffix(path: &Path, suffix: &str) -> bool {
	path.as_os_str()
		.as_encoded_bytes()
		.ends_with(suffix.as_bytes())
}
