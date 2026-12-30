use std::iter::once;
use std::path::{Path, PathBuf};

use app::Exit;
use engine::private_parent;
use ui::prose;
use ui::resource::env_name;
use workspace::CacheFolder;

use crate::failure::Failure;
use crate::machine::TEMPORARY_VARIABLE;

const GIT: &str = ".git";
const SHARED_FOLDER_LIST: [&str; 2] = ["/tmp", "/var/tmp"];

pub(crate) fn known_root_list(cache: &CacheFolder, root_list: &[PathBuf]) -> Vec<PathBuf> {
	let mut found: Vec<PathBuf> = root_list
		.first()
		.into_iter()
		.map(PathBuf::as_path)
		.chain(cache.snapshot_root())
		.filter(|root| root.symlink_metadata().is_ok() && private_parent(root).is_ok())
		.map(Path::to_path_buf)
		.collect();
	found.dedup();
	found
}

pub(crate) fn snapshot_root_list(temporary: &Path, uid: u32) -> Vec<PathBuf> {
	let name = format!("check-{uid}.snapshot");
	once(temporary)
		.chain(SHARED_FOLDER_LIST.map(Path::new))
		.map(|folder| folder.join(&name))
		.collect()
}

pub(crate) fn verify_snapshot(cache: &CacheFolder, temporary: &Path) -> Result<(), Failure> {
	if !is_in_worktree(cache.snapshot_root().unwrap_or_else(|| cache.root())) {
		return Ok(());
	}
	Err(Failure::new(
		Exit::CantCreate,
		format!(
			"no place for a copy of the commit: the temporary folder {folder} lies in a git repository, so tools would find the files beside the copy",
			folder = temporary.display()
		),
	)
	.with_help(prose!(
		"set {} to a folder outside of every repository",
		env_name(TEMPORARY_VARIABLE)
	)))
}

pub(crate) fn with_snapshot_apart(cache: CacheFolder, root_list: &[PathBuf]) -> CacheFolder {
	if !is_in_worktree(cache.root()) {
		return cache;
	}
	let apart = root_list
		.iter()
		.find(|root| !is_in_worktree(root) && private_parent(root).is_ok())
		.cloned();
	match apart {
		Some(root) => cache.with_snapshot_root(root),
		None => cache,
	}
}

fn is_in_worktree(folder: &Path) -> bool {
	folder
		.ancestors()
		.find_map(|above| above.canonicalize().ok())
		.is_some_and(|real| {
			real.ancestors()
				.any(|above| above.join(GIT).symlink_metadata().is_ok())
		})
}
