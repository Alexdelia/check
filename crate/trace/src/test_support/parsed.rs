use std::path::Path;

use crate::{Access, Trace};

pub(crate) const FOLDER: &str = "/work";

pub(crate) fn access_list(text: &str) -> Vec<(String, Access)> {
	read(text)
		.access_map
		.into_iter()
		.map(|(path, access)| (path.display().to_string(), access))
		.collect()
}

pub(crate) fn failure(text: &str) -> String {
	Trace::read(text.as_bytes(), Path::new(FOLDER))
		.unwrap_err()
		.to_string()
}

pub(crate) fn read(text: &str) -> Trace {
	Trace::read(text.as_bytes(), Path::new(FOLDER)).unwrap()
}

pub(crate) fn written_list(text: &str) -> Vec<String> {
	read(text)
		.written_set
		.into_iter()
		.map(|path| path.display().to_string())
		.collect()
}
