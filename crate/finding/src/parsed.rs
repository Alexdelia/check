use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::Finding;
use crate::clean_path::clean_path;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
	pub error_line: Option<String>,
	pub finding_list: Vec<Finding>,
	pub refusal: Option<String>,
	pub skipped: Option<String>,
	pub text: String,
}

impl Parsed {
	#[must_use]
	pub fn located(self, root: &Path, directory: &Path) -> Self {
		let clean_root = clean_path(root);
		let mut seen_set = HashSet::new();
		Self {
			error_line: self.error_line,
			finding_list: self
				.finding_list
				.into_iter()
				.map(|finding| Finding {
					path: finding
						.path
						.map(|path| relative(&directory.join(path), &clean_root)),
					..finding
				})
				.filter(|finding| seen_set.insert(finding.clone()))
				.collect(),
			refusal: self.refusal,
			skipped: self.skipped,
			text: self.text,
		}
	}

	#[must_use]
	pub fn without_missing_place(self, root: &Path) -> Self {
		Self {
			finding_list: self
				.finding_list
				.into_iter()
				.map(|finding| match &finding.path {
					Some(path) if !root.join(path).exists() => Finding {
						column: None,
						line: None,
						path: None,
						..finding
					},
					_ => finding,
				})
				.collect(),
			..self
		}
	}
}

fn relative(path: &Path, root: &Path) -> PathBuf {
	let clean = clean_path(path);
	clean.strip_prefix(root).map(clean_path).unwrap_or(clean)
}
