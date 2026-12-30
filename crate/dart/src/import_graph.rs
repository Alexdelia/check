use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use once::Key;

use crate::edge_memory::EdgeMemory;
use crate::place::{in_project, is_in_project};
use crate::uri::{Uri, joined};
use crate::{Closure, DartTree, PackageConfig, PackageMemory};

const MOST_NAME: usize = 200;
const ROOT: &str = "/";

pub struct ImportGraph<'graph> {
	config: &'graph PackageConfig,
	folder_map: BTreeMap<PathBuf, Rc<[PathBuf]>>,
	memory: EdgeMemory<'graph>,
	node_map: BTreeMap<PathBuf, Rc<Node>>,
	project_root_list: &'graph [&'graph Path],
}

#[derive(Debug, Default)]
struct Node {
	content: Option<Key>,
	next_list: Vec<PathBuf>,
	unknown_list: Vec<String>,
}

impl fmt::Debug for ImportGraph<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ImportGraph")
			.field("config", self.config)
			.field("node_map", &self.node_map)
			.finish_non_exhaustive()
	}
}

impl<'graph> ImportGraph<'graph> {
	pub fn closure(&mut self, start: &[PathBuf]) -> io::Result<Closure> {
		let mut waiting_list: Vec<PathBuf> = start
			.iter()
			.map(|path| in_project(&joined(Path::new(""), path), self.project_root_list))
			.collect();
		let mut content_map = BTreeMap::new();
		let mut unknown_set = BTreeSet::new();
		let mut name_count: BTreeMap<Key, usize> = BTreeMap::new();
		let mut whole_set = BTreeSet::new();
		while let Some(path) = waiting_list.pop() {
			if content_map.contains_key(&path) {
				continue;
			}
			let node = self.node(&path)?;
			unknown_set.extend(node.unknown_list.iter().cloned());
			if let Some(content) = node.content.filter(|_| !node.next_list.is_empty()) {
				let count = name_count.entry(content).or_default();
				*count = count.saturating_add(1);
				if *count > MOST_NAME {
					let folder = self.config.folder_of(&path);
					if whole_set.insert(folder) {
						waiting_list.extend(self.dart_file_list(folder)?.iter().cloned());
					}
					content_map.extend([(path, node.content)]);
					continue;
				}
			}
			waiting_list.extend(
				node.next_list
					.iter()
					.filter(|next| !content_map.contains_key(*next))
					.cloned(),
			);
			content_map.extend([(path, node.content)]);
		}
		Ok(Closure::new(content_map, &unknown_set))
	}

	fn dart_file_list(&mut self, folder: &Path) -> io::Result<Rc<[PathBuf]>> {
		if let Some(known) = self.folder_map.get(folder) {
			return Ok(Rc::clone(known));
		}
		let found: Rc<[PathBuf]> = self.memory.tree.dart_file_list(folder)?.into();
		drop(
			self.folder_map
				.insert(folder.to_path_buf(), Rc::clone(&found)),
		);
		Ok(found)
	}

	pub const fn new(
		tree: &'graph dyn DartTree,
		memory: &'graph dyn PackageMemory,
		config: &'graph PackageConfig,
		project_root_list: &'graph [&'graph Path],
	) -> Self {
		Self {
			config,
			folder_map: BTreeMap::new(),
			memory: EdgeMemory { memory, tree },
			node_map: BTreeMap::new(),
			project_root_list,
		}
	}

	fn new_node(&mut self, path: &Path) -> io::Result<Node> {
		let Some((content, edge)) = self.memory.edge(path)? else {
			return Ok(Node::default());
		};
		let mut node = Node {
			content: Some(content),
			..Node::default()
		};
		let Some(uri_list) = edge else {
			let folder = self.config.folder_of(path);
			node.next_list = self.dart_file_list(folder)?.to_vec();
			return Ok(node);
		};
		let folder = path.parent().unwrap_or(path);
		for uri in uri_list {
			match Uri::parse(&uri) {
				Uri::Package { name, path: inside } => {
					self.reach_package(&mut node, &uri, &name, &inside)?;
				}
				Uri::Path(next) if next.as_os_str().is_empty() => {}
				Uri::Path(next) => {
					let plain = in_project(&joined(folder, &next), self.project_root_list);
					node.next_list.extend(
						self.config
							.library_around(folder)
							.map(|library| joined_inside(library, folder, &next))
							.filter(|inside| *inside != plain),
					);
					node.next_list.push(plain);
				}
				Uri::Sdk => {}
				Uri::Unknown => node.unknown_list.push(uri),
			}
		}
		Ok(node)
	}

	fn node(&mut self, path: &Path) -> io::Result<Rc<Node>> {
		if let Some(known) = self.node_map.get(path) {
			return Ok(Rc::clone(known));
		}
		let node = Rc::new(self.new_node(path)?);
		drop(self.node_map.insert(path.to_path_buf(), Rc::clone(&node)));
		Ok(node)
	}

	fn reach_package(
		&mut self,
		node: &mut Node,
		uri: &str,
		name: &str,
		inside: &Path,
	) -> io::Result<()> {
		let Some(library) = self.config.library(name) else {
			node.unknown_list.push(uri.to_owned());
			return Ok(());
		};
		if is_in_project(library) {
			node.next_list.push(joined(library, inside));
			return Ok(());
		}
		for folder in self.config.project_library_list(name) {
			node.next_list
				.extend(self.dart_file_list(&folder)?.iter().cloned());
		}
		Ok(())
	}
}

fn joined_inside(library: &Path, folder: &Path, next: &Path) -> PathBuf {
	let inside = folder.strip_prefix(library).unwrap_or(folder);
	let whole = joined(&Path::new(ROOT).join(inside), next);
	library.join(whole.strip_prefix(ROOT).unwrap_or(&whole))
}
