use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use capture::{LocalFuture, on_thread};
use environment::EditablePath;

use crate::check_job::CheckJob;
use crate::private_folder::CheckFolder;
use crate::workplace::Workplace;

const PYTHON_PATH: &str = "PYTHONPATH";

pub(crate) fn editable_install<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
	folder: &'call CheckFolder,
) -> LocalFuture<'call, io::Result<EditablePath>> {
	Box::pin(async move {
		if !place.is_snapshot() {
			return Ok(EditablePath::default());
		}
		let shared = job.ready.environment.shared.clone();
		let root = place.root.clone();
		let copy_folder = folder.import.clone();
		on_thread(move || shared.editable_path(&root, &copy_folder)).await?
	})
}

pub(crate) fn with_python_path(
	mut env_list: Vec<(OsString, OsString)>,
	path_list: &[PathBuf],
) -> io::Result<Vec<(OsString, OsString)>> {
	if path_list.is_empty() {
		return Ok(env_list);
	}
	let own = env_list
		.iter()
		.find(|(name, value)| name == PYTHON_PATH && !value.is_empty())
		.map(|(_, value)| value.clone());
	let own_list: Vec<PathBuf> = own
		.iter()
		.flat_map(|value| env::split_paths(value))
		.collect();
	let value = env::join_paths(own_list.iter().chain(path_list)).map_err(io::Error::other)?;
	env_list.retain(|(name, _)| name != PYTHON_PATH);
	env_list.push((PYTHON_PATH.into(), value));
	Ok(env_list)
}
