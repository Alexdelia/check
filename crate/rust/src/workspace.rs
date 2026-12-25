use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::dependency_graph::DependencyGraph;

const BUILD_SCRIPT_KIND: &str = "custom-build";

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Workspace {
	pub crate_name_set: BTreeSet<String>,
	pub package_list: Vec<Package>,
	pub root: PathBuf,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Package {
	pub dependency_list: Vec<PathBuf>,
	pub directory: PathBuf,
	pub has_outside_target: bool,
	pub id: String,
	pub name: String,
}

#[derive(Debug, Deserialize)]
struct Metadata {
	packages: Vec<MetadataPackage>,
	#[serde(default)]
	resolve: DependencyGraph,
	workspace_members: BTreeSet<String>,
	workspace_root: PathBuf,
}

#[derive(Debug, Deserialize)]
struct MetadataDependency {
	path: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct MetadataPackage {
	dependencies: Vec<MetadataDependency>,
	id: String,
	manifest_path: PathBuf,
	name: String,
	source: Option<String>,
	targets: Vec<MetadataTarget>,
}

#[derive(Debug, Deserialize)]
struct MetadataTarget {
	kind: Vec<String>,
	name: String,
	#[serde(default)]
	src_path: PathBuf,
}

impl MetadataPackage {
	fn crate_name_list(&self) -> Vec<String> {
		let name = identifier(&self.name);
		let target_name_list = self
			.targets
			.iter()
			.filter(|target| target.kind.iter().all(|kind| kind != BUILD_SCRIPT_KIND))
			.map(|target| identifier(&target.name));
		[format!("{name}_tests"), name]
			.into_iter()
			.chain(target_name_list)
			.collect()
	}
}

impl Workspace {
	pub(crate) fn dependency_closure(&self, package: &Package) -> Vec<&Package> {
		let by_directory: BTreeMap<&Path, &Package> = self
			.package_list
			.iter()
			.map(|found| (found.directory.as_path(), found))
			.collect();
		let mut reached_map = BTreeMap::new();
		let mut waiting_list: Vec<&PathBuf> = package.dependency_list.iter().collect();
		while let Some(directory) = waiting_list.pop() {
			let Some(found) = by_directory.get(directory.as_path()) else {
				continue;
			};
			if found.id != package.id && reached_map.insert(&found.id, *found).is_none() {
				waiting_list.extend(&found.dependency_list);
			}
		}
		reached_map.into_values().collect()
	}

	pub(crate) fn from_metadata(json: &[u8]) -> Option<Self> {
		let metadata: Metadata = serde_json::from_slice(json).ok()?;
		let crate_name_set = metadata
			.packages
			.iter()
			.filter(|package| metadata.workspace_members.contains(&package.id))
			.flat_map(MetadataPackage::crate_name_list)
			.collect();
		let directory_map: BTreeMap<String, PathBuf> = metadata
			.packages
			.iter()
			.filter(|package| package.source.is_none())
			.filter_map(|package| {
				let directory = package.manifest_path.parent()?.to_path_buf();
				Some((package.id.clone(), directory))
			})
			.collect();
		let package_list = metadata
			.packages
			.into_iter()
			.filter_map(|package| local_package(package, &metadata.resolve, &directory_map))
			.collect();
		Some(Self {
			crate_name_set,
			package_list,
			root: metadata.workspace_root,
		})
	}

	pub(crate) fn package(&self, id: &str) -> Option<&Package> {
		self.package_list.iter().find(|package| package.id == id)
	}
}

fn identifier(name: &str) -> String {
	name.replace('-', "_")
}

fn local_package(
	package: MetadataPackage,
	graph: &DependencyGraph,
	directory_map: &BTreeMap<String, PathBuf>,
) -> Option<Package> {
	let directory = directory_map.get(&package.id)?.clone();
	let has_outside_target = package
		.targets
		.iter()
		.any(|target| target.src_path.is_absolute() && !target.src_path.starts_with(&directory));
	let dependency_set: BTreeSet<PathBuf> = package
		.dependencies
		.into_iter()
		.filter_map(|dependency| dependency.path)
		.chain(
			graph
				.nearest_list(&package.id, |id| directory_map.contains_key(id))
				.into_iter()
				.filter_map(|id| directory_map.get(id).cloned()),
		)
		.collect();
	Some(Package {
		dependency_list: dependency_set.into_iter().collect(),
		directory,
		has_outside_target,
		id: package.id,
		name: package.name,
	})
}
