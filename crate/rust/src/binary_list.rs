use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::cargo_message::Artifact;
use crate::workspace::Package;

const DYNAMIC_LIBRARY_KIND_LIST: [&str; 2] = ["cdylib", "dylib"];
const ID_SEPARATOR: &str = "::";
const PROGRAM_USER_KIND_LIST: [&str; 2] = ["bench", "test"];
const STATIC_LIBRARY_EXTENSION: &str = "rlib";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BinaryList {
	pub library_directory: Option<PathBuf>,
	pub program_list: Vec<Program>,
	pub test_list: Vec<TestBinary>,
	pub triple: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Program {
	pub is_dynamic_library: bool,
	pub package: String,
	pub path: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TestBinary {
	pub id: String,
	pub kind: String,
	pub name: String,
	pub package: String,
	pub path: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Listing {
	rust_binaries: BTreeMap<String, ListedBinary>,
	rust_build_meta: ListedBuild,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct ListedBinary {
	binary_id: String,
	binary_name: String,
	binary_path: PathBuf,
	kind: String,
	package_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct ListedBuild {
	#[serde(default)]
	non_test_binaries: BTreeMap<String, Vec<ListedProgram>>,
	platforms: ListedPlatformSet,
	target_directory: PathBuf,
}

#[derive(Debug, Deserialize)]
struct ListedPlatformSet {
	host: ListedPlatform,
	#[serde(default)]
	targets: Vec<ListedPlatform>,
}

#[derive(Debug, Deserialize)]
struct ListedPlatform {
	#[serde(default)]
	libdir: ListedLibrary,
	platform: ListedTriple,
}

#[derive(Debug, Default, Deserialize)]
struct ListedLibrary {
	path: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct ListedProgram {
	kind: String,
	path: PathBuf,
}

#[derive(Debug, Deserialize)]
struct ListedTriple {
	triple: String,
}

impl BinaryList {
	pub(crate) fn from_json(json: &[u8]) -> Option<Self> {
		let listing: Listing = serde_json::from_slice(json).ok()?;
		let build = listing.rust_build_meta;
		let platform = build.platforms.targets.into_iter().next().map_or_else(
			|| build.platforms.host.platform.triple.clone(),
			|target| target.platform.triple,
		);
		Some(Self {
			library_directory: build.platforms.host.libdir.path,
			program_list: build
				.non_test_binaries
				.into_iter()
				.flat_map(|(package, program_list)| {
					program_list
						.into_iter()
						.filter(|program| !is_static_library(&program.path))
						.map(move |program| (package.clone(), program))
				})
				.map(|(package, program)| Program {
					is_dynamic_library: DYNAMIC_LIBRARY_KIND_LIST.contains(&program.kind.as_str()),
					package,
					path: build.target_directory.join(program.path),
				})
				.collect(),
			test_list: listing
				.rust_binaries
				.into_values()
				.map(TestBinary::from)
				.collect(),
			triple: platform,
		})
	}

	pub(crate) fn object_list(&self) -> Vec<PathBuf> {
		self.test_list
			.iter()
			.map(|binary| &binary.path)
			.chain(self.program_list.iter().map(|program| &program.path))
			.cloned()
			.collect()
	}

	pub(crate) fn used_program_list(
		&self,
		binary: &TestBinary,
		dependency_list: &[&Package],
	) -> Vec<&Program> {
		let is_reached = |package: &str| {
			package == binary.package || dependency_list.iter().any(|found| found.id == package)
		};
		let mut used_list: Vec<&Program> = self
			.program_list
			.iter()
			.filter(|program| {
				program.is_dynamic_library
					|| (binary.runs_program() && is_reached(&program.package))
			})
			.collect();
		used_list.sort_unstable_by(|left, right| left.path.cmp(&right.path));
		used_list
	}

	pub(crate) fn with_example_list(mut self, artifact_list: &[Artifact]) -> Self {
		self.program_list
			.extend(artifact_list.iter().filter_map(|artifact| {
				Some(Program {
					is_dynamic_library: false,
					package: artifact.package.clone(),
					path: artifact.example.clone()?,
				})
			}));
		self
	}
}

impl TestBinary {
	pub(crate) fn group(&self) -> String {
		let package = self
			.id
			.split_once(ID_SEPARATOR)
			.map_or(self.id.as_str(), |(package, _)| package);
		format!("{package}{ID_SEPARATOR}{name}", name = self.name)
	}

	fn runs_program(&self) -> bool {
		PROGRAM_USER_KIND_LIST.contains(&self.kind.as_str())
	}
}

impl From<ListedBinary> for TestBinary {
	fn from(listed: ListedBinary) -> Self {
		Self {
			id: listed.binary_id,
			kind: listed.kind,
			name: listed.binary_name,
			package: listed.package_id,
			path: listed.binary_path,
		}
	}
}

fn is_static_library(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(STATIC_LIBRARY_EXTENSION))
}
