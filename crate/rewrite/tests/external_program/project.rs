use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::iter::once;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::System;
use capture::test_support::CaptureStep;
use futures::executor::block_on;
use rewrite::{ApplyPlace, Companion, FormatRequest, Reader, Rewrite, judge_format};
use setting::{Check, FILE_NAME, Kind, Listing, load_listed};
use tempfile::TempDir;
use tokio::sync::Semaphore;
use tree::DraftLedger;
use verdict::Subject;

use crate::program::program_on_path;

const PERMIT_COUNT: usize = 4;

pub(crate) struct Project {
	_folder: TempDir,
	ledger: DraftLedger,
	root: PathBuf,
	top: PathBuf,
}

impl Project {
	pub(crate) fn check(&self, text: &str) -> Check {
		self.write(FILE_NAME, text);
		let name_list = self.name_list();
		let path_list: Vec<&Path> = name_list.iter().map(PathBuf::as_path).collect();
		load_listed(
			Path::new(FILE_NAME),
			&|path| Ok(fs::read_to_string(self.root.join(path)).ok()),
			&Listing {
				path_list: &path_list,
				read_list: &|wanted| {
					wanted
						.iter()
						.map(|path| fs::read(self.root.join(path)).ok())
						.collect()
				},
			},
		)
		.unwrap()
		.check_list
		.remove(0)
	}

	fn env_list(&self) -> Vec<(OsString, OsString)> {
		let home = self.top.join("home").into_os_string();
		let inherited = env::var_os("PATH").unwrap();
		let path = env::join_paths(once(self.top.join("bin")).chain(env::split_paths(&inherited)));
		vec![
			("HOME".into(), home.clone()),
			("PATH".into(), path.unwrap()),
			("TMPDIR".into(), home),
		]
	}

	pub(crate) fn judge(&self, check: &Check, path_list: &[&OsStr]) -> Rewrite {
		let Kind::Format(format) = &check.kind else {
			panic!("{name} is no formatter", name = check.name);
		};
		let companion_list: Vec<Companion> = self
			.name_list()
			.into_iter()
			.filter(|name| {
				format
					.config_name_list
					.iter()
					.any(|config| name.ends_with(config))
			})
			.map(|name| Companion::found(&self.root, name))
			.collect();
		let subject_list: Vec<Subject> = path_list
			.iter()
			.map(|path| Subject::File(path.into()))
			.collect();
		block_on(judge_format(&FormatRequest {
			check,
			companion_list: &companion_list,
			env_list: &self.env_list(),
			format,
			permit: &Semaphore::new(PERMIT_COUNT),
			permit_count: PERMIT_COUNT,
			progress: &|_| {},
			reader: &self.reader(),
			root: &self.root,
			scratch: &self.top.join("scratch"),
			settled: &|_| {},
			step: &CaptureStep(&System),
			subject_list: &subject_list,
		}))
	}

	pub(crate) fn name_list(&self) -> Vec<PathBuf> {
		let mut found = Vec::new();
		let mut open = vec![self.root.clone()];
		while let Some(folder) = open.pop() {
			for entry in fs::read_dir(folder).unwrap() {
				let place = entry.unwrap().path();
				if place.is_dir() {
					open.push(place);
				} else {
					found.push(place.strip_prefix(&self.root).unwrap().to_path_buf());
				}
			}
		}
		found.sort();
		found
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		let root = top.join("project");
		fs::create_dir_all(&root).unwrap();
		fs::create_dir_all(top.join("home")).unwrap();
		Self {
			_folder: folder,
			ledger: DraftLedger::new(top.join("draft")),
			root,
			top,
		}
	}

	pub(crate) fn place(&self) -> ApplyPlace<'_> {
		ApplyPlace {
			ledger: &self.ledger,
			root: &self.root,
			thread_count: 2,
		}
	}

	pub(crate) fn read(&self, path: impl AsRef<Path>) -> Vec<u8> {
		fs::read(self.root.join(path)).unwrap()
	}

	fn reader(&self) -> Reader {
		let root = self.root.clone();
		Arc::new(move |path| match fs::read(root.join(path)) {
			Ok(content) => Ok(Some(content)),
			Err(cause) if cause.kind() == ErrorKind::NotFound => Ok(None),
			Err(cause) => Err(cause),
		})
	}

	pub(crate) fn root(&self) -> &Path {
		&self.root
	}

	pub(crate) fn scratch_count(&self) -> usize {
		fs::read_dir(self.top.join("scratch")).map_or(0, Iterator::count)
	}

	pub(crate) fn write(&self, path: impl AsRef<Path>, content: impl AsRef<[u8]>) {
		let place = self.root.join(path);
		fs::create_dir_all(place.parent().unwrap()).unwrap();
		fs::write(place, content).unwrap();
	}

	pub(crate) fn write_program(&self, name: &str, script: &str) {
		let folder = self.top.join("bin");
		let bash = program_on_path("bash").unwrap();
		let place = folder.join(name);
		fs::create_dir_all(folder).unwrap();
		fs::write(&place, format!("#!{bash}\n{script}", bash = bash.display())).unwrap();
		fs::set_permissions(place, Permissions::from_mode(0o755)).unwrap();
	}
}

pub(crate) fn failed_list(rewrite: &Rewrite) -> Vec<String> {
	rewrite
		.judgment
		.failed_list
		.iter()
		.map(|unit| {
			let finding = &unit.failure.finding_list[0];
			format!(
				"{place}: {message}",
				message = finding.message,
				place = finding.place()
			)
		})
		.collect()
}
