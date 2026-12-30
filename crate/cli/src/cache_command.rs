use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use app::Exit;
use cli_core::once::Store;
use jiff::Timestamp;
use ui::prose;
use ui::resource::{age, path, size, value};
use workspace::CacheFolder;

use crate::cache_sweep::{sweep, sweep_apart};
use crate::cached_repository::CachedRepository;
use crate::failure::Failure;
use crate::folder_content::byte_count;
use crate::screen::Screen;
use crate::table::Cell;

pub(crate) struct CachePlace {
	pub cache: CacheFolder,
	pub snapshot_root_list: Vec<PathBuf>,
}

pub(crate) fn cache_clean(
	place: &CachePlace,
	now: Timestamp,
	older_than: Option<Duration>,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let unused_for = older_than.unwrap_or_default();
	let mut swept = sweep(&place.cache, now, unused_for)
		.map_err(|error| Failure::at(place.cache.root(), &error))?;
	for root in &place.snapshot_root_list {
		sweep_apart(root, now, unused_for, &mut swept)
			.map_err(|error| Failure::at(root, &error))?;
	}
	for held in &swept.held_list {
		screen.warning(
			prose!("kept, a running check uses {}", path::file(held)),
			None,
		)?;
	}
	screen.info(&[value("removed"), size(swept.byte_count)])?;
	Ok(Exit::Ok)
}

pub(crate) fn cache_status(
	place: &CachePlace,
	now: Timestamp,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let result = Store::open(&place.cache.verdict())
		.size()
		.map_err(|error| Failure::at(&place.cache.verdict(), &error))?;
	let mut row_list = vec![vec![
		Cell::new(path::file(&place.cache.verdict())),
		Cell::new(size(result.byte_count)),
	]];
	for repository in CachedRepository::list(&place.cache) {
		let mut row = vec![
			Cell::new(path::file(repository.shown())),
			Cell::new(size(repository.byte_count())),
		];
		row.extend(
			repository
				.used()
				.map(|used| Cell::new(age(elapsed(now, used)))),
		);
		row_list.push(row);
	}
	row_list.extend(place.snapshot_root_list.iter().map(|root| {
		vec![
			Cell::new(path::file(root)),
			Cell::new(size(byte_count(root))),
		]
	}));
	screen.table(&row_list)?;
	Ok(Exit::Ok)
}

fn elapsed(now: Timestamp, used: SystemTime) -> Duration {
	SystemTime::try_from(now)
		.unwrap_or(SystemTime::UNIX_EPOCH)
		.duration_since(used)
		.unwrap_or_default()
}
