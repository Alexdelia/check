use std::path::Path;

use tempfile::tempfile_in;
use tree::Git;
use workspace::CacheFolder;

use crate::failure::Failure;
use crate::process_host::ProcessHost;
use crate::snapshot_place::with_snapshot_apart;

pub(crate) const CACHE_VARIABLE: &str = "CHECK_CACHE_DIR";
const FOLDER_IN_GIT: &str = "check";
const NOWHERE: &str = "/dev/null/check";

pub(crate) fn cache_place(host: &ProcessHost) -> Result<Option<CacheFolder>, Failure> {
	let wanted = CacheFolder::find(&host.caller)?;
	let is_chosen = host
		.caller
		.variable(CACHE_VARIABLE)
		.is_some_and(|given| !given.is_empty());
	let is_kept = wanted
		.as_ref()
		.is_some_and(|folder| is_chosen || is_writable(folder.root()));
	let found = if is_kept {
		wanted
	} else {
		folder_in_git(host)
			.filter(|folder| is_writable(folder.root()))
			.or(wanted)
	};
	Ok(found.map(|folder| with_snapshot_apart(folder, &host.snapshot_root_list)))
}

pub(crate) fn nowhere() -> CacheFolder {
	CacheFolder::new(NOWHERE.into())
}

fn folder_in_git(host: &ProcessHost) -> Option<CacheFolder> {
	let git = Git::discover(host.capture, &host.caller.directory)
		.ok()
		.flatten()?;
	Some(CacheFolder::new(git.common_dir().join(FOLDER_IN_GIT)))
}

fn is_writable(folder: &Path) -> bool {
	folder
		.ancestors()
		.find(|known| known.symlink_metadata().is_ok())
		.is_some_and(|known| tempfile_in(known).is_ok())
}
