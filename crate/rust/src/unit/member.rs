use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

const MACRO: &str = "proc-macro";
const SCRIPT: &str = "custom-build";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Member {
	pub directory: PathBuf,
	pub name: String,
	pub runs_code: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Membership {
	pub member_list: Vec<Member>,
	pub root: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemberDepth {
	Graph,
	Name,
}

#[derive(Debug, Deserialize)]
struct Dependency {
	pkg: String,
}

#[derive(Debug, Deserialize)]
struct Metadata {
	packages: Vec<Package>,
	resolve: Option<Resolve>,
	workspace_members: BTreeSet<String>,
	workspace_root: PathBuf,
}

#[derive(Debug, Deserialize)]
struct Node {
	deps: Vec<Dependency>,
	id: String,
}

#[derive(Debug, Deserialize)]
struct Package {
	id: String,
	manifest_path: PathBuf,
	name: String,
	source: Option<String>,
	targets: Vec<Target>,
}

#[derive(Debug, Deserialize)]
struct Resolve {
	nodes: Vec<Node>,
}

#[derive(Debug, Deserialize)]
struct Target {
	kind: Vec<String>,
}

impl MemberDepth {
	#[must_use]
	pub fn argument_list(self) -> Vec<&'static str> {
		let plain = ["metadata", "--format-version", "1"];
		let depth = (self == Self::Name).then_some("--no-deps");
		plain.into_iter().chain(depth).collect()
	}
}

impl Package {
	fn has(&self, wanted: &str) -> bool {
		self.targets
			.iter()
			.any(|target| target.kind.iter().any(|kind| kind == wanted))
	}
}

impl Membership {
	#[must_use]
	pub fn read(metadata: &[u8]) -> Option<Self> {
		let found: Metadata = serde_json::from_slice(metadata).ok()?;
		let macro_set: BTreeSet<&str> = found
			.packages
			.iter()
			.filter(|package| package.has(MACRO))
			.map(|package| package.id.as_str())
			.collect();
		let edge_map: BTreeMap<&str, Vec<&str>> = found
			.resolve
			.iter()
			.flat_map(|resolve| &resolve.nodes)
			.map(|node| {
				let near = node.deps.iter().map(|known| known.pkg.as_str());
				(node.id.as_str(), near.collect())
			})
			.collect();
		Some(Self {
			member_list: found
				.packages
				.iter()
				.filter(|package| {
					package.source.is_none() || found.workspace_members.contains(&package.id)
				})
				.map(|package| Member {
					directory: package
						.manifest_path
						.parent()
						.map_or_else(PathBuf::new, Path::to_path_buf),
					name: package.name.clone(),
					runs_code: package.has(SCRIPT) || reaches(&package.id, &edge_map, &macro_set),
				})
				.collect(),
			root: found.workspace_root,
		})
	}
}

fn reaches(from: &str, edge_map: &BTreeMap<&str, Vec<&str>>, wanted_set: &BTreeSet<&str>) -> bool {
	let mut seen_set = BTreeSet::new();
	let mut waiting_list = vec![from];
	while let Some(package) = waiting_list.pop() {
		if wanted_set.contains(package) {
			return true;
		}
		if seen_set.insert(package) {
			waiting_list.extend(edge_map.get(package).into_iter().flatten());
		}
	}
	false
}
