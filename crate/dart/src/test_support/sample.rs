use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use once::Key;
use tempfile::TempDir;

use crate::test_support::kept_value::KeptValue;
use crate::{Closure, DartFile, DartTree, DiskTree, ImportGraph, PackageConfig};

const CONFIG: &str = r#"{"packages": [
	{"name": "app", "rootUri": "../", "packageUri": "lib/"},
	{"name": "far", "rootUri": "file:///cache/far", "packageUri": "lib/"},
	{"name": "tied", "rootUri": "file:///cache/tied", "packageUri": "lib/"},
	{"name": "near", "rootUri": "../near", "packageUri": "lib/"}
]}"#;
const GRAPH: &str = r#"{"packages": [
	{"name": "far"},
	{"name": "tied", "dependencies": ["near"]},
	{"name": "near"}
]}"#;

pub(crate) struct Sample {
	pub folder: TempDir,
	pub memory: KeptValue,
	pub read_list: RefCell<Vec<PathBuf>>,
}

struct CountedTree<'sample> {
	disk: DiskTree<'sample>,
	read_list: &'sample RefCell<Vec<PathBuf>>,
}

impl DartTree for CountedTree<'_> {
	fn content(&self, path: &Path) -> io::Result<Option<Key>> {
		self.disk.content(path)
	}

	fn dart_file_list(&self, folder: &Path) -> io::Result<Vec<PathBuf>> {
		self.disk.dart_file_list(folder)
	}

	fn read(&self, path: &Path) -> io::Result<Option<DartFile>> {
		self.read_list.borrow_mut().push(path.to_path_buf());
		self.disk.read(path)
	}
}

impl Sample {
	pub(crate) fn closure(&self) -> Closure {
		self.closure_of(&["test/a_test.dart"]).unwrap()
	}

	pub(crate) fn closure_of(&self, start_list: &[&str]) -> io::Result<Closure> {
		let root_list = [self.root()];
		let config = PackageConfig::parse(CONFIG, Some(GRAPH), Path::new(""), &root_list).unwrap();
		let tree = CountedTree {
			disk: DiskTree::new(self.root()),
			read_list: &self.read_list,
		};
		let start: Vec<PathBuf> = start_list.iter().map(PathBuf::from).collect();
		ImportGraph::new(&tree, &self.memory, &config, &root_list).closure(&start)
	}

	pub(crate) fn new(file_list: &[(&str, &str)]) -> Self {
		let sample = Self {
			folder: TempDir::new().unwrap(),
			memory: KeptValue::default(),
			read_list: RefCell::default(),
		};
		for (path, text) in file_list {
			sample.write(path, text.as_bytes());
		}
		sample
	}

	pub(crate) fn root(&self) -> &Path {
		self.folder.path()
	}

	pub(crate) fn shown(&self) -> String {
		shown(&self.closure())
	}

	pub(crate) fn write(&self, path: &str, content: &[u8]) {
		let whole = self.root().join(path);
		fs::create_dir_all(whole.parent().unwrap()).unwrap();
		fs::write(whole, content).unwrap();
	}
}

pub(crate) fn shown(closure: &Closure) -> String {
	closure
		.path_set
		.iter()
		.map(|path| path.display().to_string())
		.collect::<Vec<_>>()
		.join(" ")
}
