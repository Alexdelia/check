use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use environment::Caller;
use once::KeyEncoder;
use tempfile::TempDir;

use crate::{RepositoryFolder, TerminalFile};

const OWNER_ONLY: u32 = 0o600;

struct Bench {
	folder: TempDir,
	repository: RepositoryFolder,
}

impl Bench {
	fn directory(&self, name: &str) -> PathBuf {
		let path = self.folder.path().canonicalize().unwrap().join(name);
		fs::create_dir_all(&path).unwrap();
		path
	}

	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		Self {
			repository: RepositoryFolder {
				id: KeyEncoder::new("repository", 1).key(),
				path: top.join("cache"),
				snapshot: top.join("snapshot"),
			},
			folder,
		}
	}
}

#[test]
fn folders_and_variables_come_back() {
	let bench = Bench::new();
	let root = bench.directory("root");
	let odd = bench
		.directory("tool")
		.join(OsStr::from_bytes(b"\xff \"\n"));
	fs::create_dir_all(&odd).unwrap();
	let known = TerminalFile {
		folder_list: vec![odd.clone()],
		variable_map: BTreeMap::from([("ODD_HOME".into(), odd.into())]),
	};
	known.write(&bench.repository, &root).unwrap();
	assert_eq!(TerminalFile::read(&bench.repository, &root), Some(known));
	let mode = fs::metadata(bench.repository.terminal())
		.unwrap()
		.permissions()
		.mode();
	assert_eq!(mode & 0o777, OWNER_ONLY);
	assert_eq!(fs::read_dir(bench.repository.root()).unwrap().count(), 1);
}

#[test]
fn environment_of_one_worktree_is_not_the_one_of_another() {
	let bench = Bench::new();
	let [one, other] = ["one", "other"].map(|name| bench.directory(name));
	let active = bench.directory("one/venv");
	let known = TerminalFile {
		folder_list: vec![active.clone(), bench.directory("bin")],
		variable_map: BTreeMap::from([
			("VIRTUAL_ENV".into(), active.into()),
			("PUB_CACHE".into(), bench.directory("pub").into()),
		]),
	};
	known.write(&bench.repository, &one).unwrap();
	let read = |root: &PathBuf| TerminalFile::read(&bench.repository, root).unwrap();
	assert_eq!(read(&one).folder_list, [bench.directory("bin")]);
	assert_eq!(read(&one).variable_map, known.variable_map);
	assert_eq!(
		read(&other).variable_map.keys().collect::<Vec<_>>(),
		["PUB_CACHE"]
	);
	let own = bench.directory("other/venv");
	assert_eq!(read(&other).variable_map[OsStr::new("VIRTUAL_ENV")], own);
}

#[test]
fn folder_that_is_gone_no_longer_counts() {
	let bench = Bench::new();
	let root = bench.directory("root");
	let tool = bench.directory("tool");
	TerminalFile {
		folder_list: vec![tool.clone()],
		variable_map: BTreeMap::from([("TOOL_HOME".into(), tool.clone().into())]),
	}
	.write(&bench.repository, &root)
	.unwrap();
	fs::remove_dir(tool).unwrap();
	assert_eq!(
		TerminalFile::read(&bench.repository, &root),
		Some(TerminalFile::default())
	);
}

#[test]
fn file_that_is_no_terminal_file_counts_as_none() {
	let bench = Bench::new();
	let root = bench.directory("root");
	assert_eq!(TerminalFile::read(&bench.repository, &root), None);
	let known = TerminalFile {
		folder_list: vec![bench.directory("bin")],
		..TerminalFile::default()
	};
	known.write(&bench.repository, &root).unwrap();
	let path = bench.repository.terminal();
	let text = fs::read(&path).unwrap();
	for wrong in [text.split_last().unwrap().1, b"", b"null", b"\xff", b"[1]"] {
		fs::write(&path, wrong).unwrap();
		assert_eq!(TerminalFile::read(&bench.repository, &root), None);
	}
	known.write(&bench.repository, &root).unwrap();
	assert_eq!(TerminalFile::read(&bench.repository, &root), Some(known));
}

#[test]
fn unchanged_file_is_not_written_again() {
	let bench = Bench::new();
	let root = bench.directory("root");
	let known = TerminalFile::of(&Caller {
		variable_map: BTreeMap::from([("PATH".into(), bench.directory("bin").into())]),
		..Caller::default()
	});
	known.write(&bench.repository, &root).unwrap();
	let folder = bench.repository.root().to_path_buf();
	let before = fs::metadata(&folder).unwrap().modified().unwrap();
	known.write(&bench.repository, &root).unwrap();
	assert_eq!(fs::metadata(&folder).unwrap().modified().unwrap(), before);
}

#[test]
fn each_folder_of_a_list_is_moved_and_the_list_lives_as_long_as_its_environment() {
	let bench = Bench::new();
	let [one, other] = ["one", "other"].map(|name| bench.directory(name));
	let conda = bench.directory("conda");
	drop(bench.directory("conda/lib"));
	let joined = |entry_list: &[&Path]| {
		entry_list
			.iter()
			.map(|entry| entry.as_os_str())
			.collect::<Vec<_>>()
			.join(OsStr::new(":"))
	};
	let gone = Path::new("/nowhere/at/all");
	let value = |root: &Path| joined(&[&root.join("a"), &conda.join("lib"), gone, &root.join("b")]);
	TerminalFile {
		folder_list: Vec::new(),
		variable_map: BTreeMap::from([
			("CONDA_PREFIX".into(), conda.clone().into()),
			("LD_LIBRARY_PATH".into(), value(&one)),
		]),
	}
	.write(&bench.repository, &one)
	.unwrap();
	let read = |root: &Path| {
		TerminalFile::read(&bench.repository, root)
			.unwrap()
			.variable_map
	};
	for root in [&one, &other] {
		assert_eq!(read(root)[OsStr::new("LD_LIBRARY_PATH")], value(root));
	}
	fs::remove_dir_all(&conda).unwrap();
	assert_eq!(read(&one), BTreeMap::new());
}

#[test]
fn folder_named_from_the_project_stays_as_it_is() {
	let bench = Bench::new();
	let root = env::current_dir().unwrap().canonicalize().unwrap();
	let known = TerminalFile {
		folder_list: Vec::new(),
		variable_map: BTreeMap::from([("UV_PROJECT_ENVIRONMENT".into(), "src/own".into())]),
	};
	known.write(&bench.repository, &root).unwrap();
	assert_eq!(TerminalFile::read(&bench.repository, &root), Some(known));
}
