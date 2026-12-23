use std::ffi::OsString;
use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Mutex, PoisonError};
use std::thread;

use crate::SeedReport;
use crate::folder_copy::{copy_file, entry_list};
use crate::unit_folder::{BUILD_FOLDER, UnitFolder};

const OLD_LAYOUT_LIST: [&str; 2] = [".fingerprint", "deps"];
const PROCESS_FOLDER: &str = "/proc";
const ROOT_FILE_LIST: [&str; 2] = [".rustc_info.json", "CACHEDIR.TAG"];
const TEMPORARY_MARK: &str = ".seed-";

#[derive(Clone, Debug, Eq, PartialEq)]
struct PackageFolder {
	path: PathBuf,
	unit_list: Vec<UnitFolder>,
}

impl PackageFolder {
	fn copy(&self, from: &Path, temporary: &Path) -> io::Result<SeedReport> {
		let inside = self.path.strip_prefix(from).map_err(io::Error::other)?;
		let mut report = SeedReport::default();
		for unit in &self.unit_list {
			if let Some(copied) = unit.copy(&temporary.join(inside).join(unit.name()))? {
				report = report.with(copied);
			}
		}
		Ok(SeedReport {
			package: usize::from(report.unit > 0),
			..report
		})
	}
}

pub fn seed_target(
	from: &Path,
	to: &Path,
	member_list: &[String],
) -> io::Result<Option<SeedReport>> {
	if !is_empty(to)? {
		return Ok(None);
	}
	let Some(package_list) = package_list(from, member_list)? else {
		return Ok(None);
	};
	let Some(temporary) = temporary_folder(to)? else {
		return Ok(None);
	};
	let seeded = filled(from, &temporary, &package_list).and_then(|report| {
		if report.unit == 0 {
			return Ok(None);
		}
		placed(&temporary, to).map(|is_placed| is_placed.then_some(report))
	});
	if temporary.exists() {
		fs::remove_dir_all(&temporary)?;
	}
	seeded
}

fn build_folder_list(from: &Path) -> io::Result<Option<Vec<PathBuf>>> {
	let mut profile_list = Vec::new();
	for path in entry_list(from)? {
		if !path.is_dir() {
			continue;
		}
		profile_list.extend(
			entry_list(&path)?
				.into_iter()
				.filter(|inner| inner.is_dir()),
		);
		profile_list.push(path);
	}
	profile_list.retain(|path| path.join(BUILD_FOLDER).is_dir());
	let is_old = profile_list.iter().any(|profile| {
		OLD_LAYOUT_LIST
			.iter()
			.any(|name| profile.join(name).exists())
	});
	Ok((!is_old && !profile_list.is_empty()).then(|| {
		profile_list
			.into_iter()
			.map(|profile| profile.join(BUILD_FOLDER))
			.collect()
	}))
}

fn filled(from: &Path, temporary: &Path, package_list: &[PackageFolder]) -> io::Result<SeedReport> {
	for name in ROOT_FILE_LIST {
		let source = from.join(name);
		if source.is_file() {
			let _: u64 = copy_file(&source, &temporary.join(name))?;
		}
	}
	let worker_count = thread::available_parallelism().map_or(1, NonZeroUsize::get);
	let waiting = Mutex::new(package_list.iter());
	let total = Mutex::new(Ok(SeedReport::default()));
	thread::scope(|scope| {
		for _ in 0..worker_count {
			drop(scope.spawn(|| {
				loop {
					let next = waiting
						.lock()
						.unwrap_or_else(PoisonError::into_inner)
						.next();
					let Some(package) = next else {
						return;
					};
					let copied = package.copy(from, temporary);
					let mut known = total.lock().unwrap_or_else(PoisonError::into_inner);
					match (known.as_ref(), copied) {
						(Ok(report), Ok(more)) => *known = Ok(report.with(more)),
						(Ok(_), Err(error)) => *known = Err(error),
						(Err(_), _) => return,
					}
				}
			}));
		}
	});
	total.into_inner().unwrap_or_else(PoisonError::into_inner)
}

fn is_empty(folder: &Path) -> io::Result<bool> {
	match fs::read_dir(folder) {
		Ok(mut entry_list) => Ok(entry_list.next().is_none()),
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
		Err(error) => Err(error),
	}
}

fn package_folder(path: PathBuf) -> io::Result<Option<PackageFolder>> {
	let unit_list: Option<Vec<UnitFolder>> = entry_list(&path)?
		.into_iter()
		.map(UnitFolder::open)
		.collect();
	let Some(known_list) = unit_list else {
		return Ok(None);
	};
	for unit in &known_list {
		if !unit.is_movable()? {
			return Ok(None);
		}
	}
	Ok(Some(PackageFolder {
		path,
		unit_list: known_list,
	}))
}

fn package_list(from: &Path, member_list: &[String]) -> io::Result<Option<Vec<PackageFolder>>> {
	if !from.is_dir() {
		return Ok(None);
	}
	let Some(build_folder_list) = build_folder_list(from)? else {
		return Ok(None);
	};
	let mut package_list = Vec::new();
	for build_folder in build_folder_list {
		for path in entry_list(&build_folder)? {
			let is_member = path
				.file_name()
				.is_some_and(|name| member_list.iter().any(|member| name == member.as_str()));
			if !is_member {
				package_list.extend(package_folder(path)?);
			}
		}
	}
	Ok(Some(package_list))
}

fn placed(temporary: &Path, to: &Path) -> io::Result<bool> {
	match fs::rename(temporary, to) {
		Ok(()) => Ok(true),
		Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty => Ok(false),
		Err(error) => Err(error),
	}
}

fn temporary_folder(to: &Path) -> io::Result<Option<PathBuf>> {
	let Some((parent, name)) = to.parent().zip(to.file_name()) else {
		return Ok(None);
	};
	fs::create_dir_all(parent)?;
	let mut prefix = OsString::from(".");
	prefix.push(name);
	prefix.push(TEMPORARY_MARK);
	remove_abandoned(parent, &prefix.to_string_lossy())?;
	prefix.push(process::id().to_string());
	let temporary = parent.join(prefix);
	match DirBuilder::new().create(&temporary) {
		Ok(()) => Ok(Some(temporary)),
		Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(None),
		Err(error) => Err(error),
	}
}

fn remove_abandoned(parent: &Path, prefix: &str) -> io::Result<()> {
	let process_folder = Path::new(PROCESS_FOLDER);
	if !process_folder.join("self").exists() {
		return Ok(());
	}
	for path in entry_list(parent)? {
		let owner = path
			.file_name()
			.map(|name| name.to_string_lossy().into_owned())
			.and_then(|name| name.strip_prefix(prefix).map(str::to_owned));
		if owner.is_some_and(|process| !process_folder.join(process).exists()) {
			fs::remove_dir_all(&path)?;
		}
	}
	Ok(())
}
