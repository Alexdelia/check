use std::path::Path;

use object::{AtomTable, archive_table, object_table};

use crate::Link;
use crate::unfound_library::unfound_library;

const C_ARCHIVE_EXTENSION: &str = "a";
const PROFILER_PREFIX: &[u8] = b"libprofiler_builtins";

pub(crate) fn content_table(content: &[u8]) -> Option<AtomTable> {
	archive_table(content)
		.or_else(|_| object_table(content))
		.ok()
}

pub(crate) fn must_know_toolchain_file(link: &Link, path: &Path) -> bool {
	unfound_library(link).is_some()
		|| path
			.extension()
			.is_some_and(|extension| extension == C_ARCHIVE_EXTENSION)
		|| path
			.file_name()
			.is_some_and(|name| name.as_encoded_bytes().starts_with(PROFILER_PREFIX))
}
