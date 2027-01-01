use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::{Listing, ProjectView};

#[derive(Default)]
pub(crate) struct Sample {
	pub directory: PathBuf,
	pub file_map: BTreeMap<PathBuf, String>,
	pub link: Option<(PathBuf, PathBuf)>,
	pub unlisted_map: BTreeMap<PathBuf, String>,
}

impl Sample {
	pub(crate) fn found(&self) -> Option<Vec<String>> {
		let path_list: Vec<&Path> = self
			.file_map
			.keys()
			.map(PathBuf::as_path)
			.chain(self.link.as_ref().map(|(link, _)| link.as_path()))
			.collect();
		let text = |path: &Path| {
			self.file_map
				.get(path)
				.or_else(|| self.unlisted_map.get(path))
				.cloned()
		};
		let read_list = |wanted: &[&Path]| {
			wanted
				.iter()
				.map(|path| text(path).map(String::into_bytes))
				.collect()
		};
		let read = |path: &Path| Ok(text(path));
		let own_path = |path: &Path| {
			let (link, target) = self.link.as_ref()?;
			let rest = path.strip_prefix(link).ok()?;
			Some(target.join(rest).components().collect())
		};
		let listing = Listing {
			path_list: &path_list,
			read_list: &read_list,
		};
		let disk_name = |folder: &Path| self.name_list(folder);
		let project = ProjectView::new(&read, Some(listing))
			.with_own_path(&own_path)
			.with_disk_name(&disk_name);
		let source_map = project.formatted_source(&self.directory)?;
		let mut shown_list: Vec<String> = source_map
			.iter()
			.map(|(path, edition)| {
				format!(
					"{path} {edition}",
					edition = edition.as_deref().unwrap_or("-"),
					path = path.display()
				)
			})
			.collect();
		shown_list.sort();
		Some(shown_list)
	}

	fn name_list(&self, folder: &Path) -> Vec<OsString> {
		self.file_map
			.keys()
			.chain(self.unlisted_map.keys())
			.filter_map(|path| path.strip_prefix(folder).ok()?.components().next())
			.map(|name| name.as_os_str().to_owned())
			.collect()
	}

	pub(crate) fn shown(&self) -> String {
		self.found().unwrap().join("\n")
	}
}

pub(crate) fn package(rest: &str) -> String {
	format!("[package]\nname = \"p\"\n{rest}")
}

pub(crate) fn sample(file_list: &[(&str, &str)]) -> Sample {
	Sample {
		file_map: file_list
			.iter()
			.map(|(path, text)| (PathBuf::from(path), (*text).to_owned()))
			.collect(),
		..Sample::default()
	}
}
