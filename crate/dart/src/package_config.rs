use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::package_graph::PackageGraph;
use crate::place::{PackagePlace, in_project, is_in_project};
use crate::uri::{Uri, joined};

const TOOL_FOLDER: &str = ".dart_tool";

#[derive(Debug, Deserialize)]
struct ConfigFile {
	packages: Vec<ConfigPackage>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigPackage {
	name: String,
	#[serde(default)]
	package_uri: String,
	root_uri: String,
}

#[derive(Clone, Debug)]
pub struct PackageConfig {
	graph: Option<PackageGraph>,
	place_map: BTreeMap<String, PackagePlace>,
}

impl PackageConfig {
	pub(crate) fn folder_of(&self, path: &Path) -> &Path {
		self.place_map
			.values()
			.map(|place| place.folder.as_path())
			.filter(|folder| is_in_project(folder) && path.starts_with(folder))
			.max_by_key(|folder| folder.components().count())
			.unwrap_or_else(|| Path::new(""))
	}

	pub(crate) fn library(&self, name: &str) -> Option<&Path> {
		self.place_map
			.get(name)
			.map(|place| place.library.as_path())
	}

	pub(crate) fn library_around(&self, folder: &Path) -> impl Iterator<Item = &Path> {
		self.place_map
			.values()
			.map(|place| place.library.as_path())
			.filter(move |library| folder.starts_with(library))
	}

	#[must_use]
	pub fn parse(
		config: &str,
		graph: Option<&str>,
		resolution_root: &Path,
		project_root_list: &[&Path],
	) -> Option<Self> {
		let file: ConfigFile = serde_json::from_str(config).ok()?;
		let folder = resolution_root.join(TOOL_FOLDER);
		let mut place_map = BTreeMap::new();
		for package in file.packages {
			let Uri::Path(root) = Uri::parse(&package.root_uri) else {
				return None;
			};
			let Uri::Path(library) = Uri::parse(&package.package_uri) else {
				return None;
			};
			let place = in_project(&joined(&folder, &root), project_root_list);
			drop(place_map.insert(
				package.name,
				PackagePlace {
					library: joined(&place, &library),
					folder: place,
				},
			));
		}
		Some(Self {
			graph: graph.and_then(PackageGraph::parse),
			place_map,
		})
	}

	pub(crate) fn project_library_list(&self, outside: &str) -> Vec<PathBuf> {
		let reached_set = self
			.graph
			.as_ref()
			.and_then(|graph| graph.reached_set(outside));
		self.place_map
			.iter()
			.filter(|(name, place)| {
				is_in_project(&place.folder)
					&& reached_set
						.as_ref()
						.is_none_or(|known| known.contains(name.as_str()))
			})
			.map(|(_, place)| place.library.clone())
			.collect()
	}
}
