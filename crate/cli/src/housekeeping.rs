use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use app::Context;
use cli_core::config::format_duration;
use cli_core::once::Store;
use cli_core::proc::Program;
use jiff::Timestamp;
use workspace::CacheFolder;

use crate::cache_place::CACHE_VARIABLE;
use crate::cached_repository::note_place;
use crate::process_host::ProcessHost;
use crate::worktree_scope::{GIT_ENTRY, worktree_folder};

const COMMON_FOLDER_FILE: &str = "commondir";
const GIT_FOLDER_START: &str = "gitdir:";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Housekeeping<'cache> {
	cache: &'cache CacheFolder,
	is_due: bool,
	retention: Duration,
}

impl<'cache> Housekeeping<'cache> {
	pub(crate) fn before_run(
		cache: &'cache CacheFolder,
		now: Timestamp,
		retention: Duration,
	) -> Self {
		let folder = cache.verdict();
		Self {
			cache,
			is_due: folder.is_dir() && Store::open(&folder).sweep_due(now),
			retention,
		}
	}

	pub(crate) fn done(&self, host: &ProcessHost, context: &Context<'_>) {
		let root = worktree_folder(&host.caller.directory);
		let _: Option<()> = note_place(self.cache, &common_folder(&root), &root).ok();
		if let Some(program) = host.running.as_deref().filter(|_| self.is_due) {
			let retention = format_duration(self.retention);
			let sweep = Program::new(program, self.cache.root())
				.arg_list(["cache", "clean", "--older-than", &retention])
				.env(CACHE_VARIABLE, self.cache.root());
			drop((context.detach)(&sweep));
		}
	}
}

pub(crate) fn common_folder(root: &Path) -> PathBuf {
	let entry = root.join(GIT_ENTRY);
	if entry.is_dir() {
		return entry;
	}
	let Some(git_folder) = fs::read_to_string(&entry)
		.ok()
		.and_then(|text| Some(root.join(text.strip_prefix(GIT_FOLDER_START)?.trim())))
	else {
		return root.to_path_buf();
	};
	fs::read_to_string(git_folder.join(COMMON_FOLDER_FILE))
		.map(|text| git_folder.join(text.trim()))
		.unwrap_or(git_folder)
}
