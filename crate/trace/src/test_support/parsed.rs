use std::collections::BTreeSet;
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
	Trace::read(with_end(text).as_bytes(), Path::new(FOLDER)).unwrap()
}

pub(crate) fn written_list(text: &str) -> Vec<String> {
	read(text)
		.written_set
		.into_iter()
		.map(|path| path.display().to_string())
		.collect()
}

fn with_end(text: &str) -> String {
	let process_set: BTreeSet<&str> = text
		.lines()
		.filter_map(|line| line.split(' ').next())
		.collect();
	let mut whole = text.to_owned();
	for process in process_set {
		whole.push_str(process);
		whole.push_str(" +++ exited with 0 +++\n");
	}
	whole
}
