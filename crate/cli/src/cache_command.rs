use std::time::{Duration, SystemTime};

use app::Exit;
use cli_core::once::Store;
use jiff::Timestamp;
use ui::prose;
use ui::resource::{age, path, size, value};
use workspace::CacheFolder;

use crate::cache_sweep::sweep;
use crate::cached_repository::CachedRepository;
use crate::failure::Failure;
use crate::screen::Screen;
use crate::table::Cell;

pub(crate) fn cache_clean(
	cache: &CacheFolder,
	now: Timestamp,
	older_than: Option<Duration>,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let swept = sweep(cache, now, older_than.unwrap_or_default())
		.map_err(|error| Failure::at(cache.root(), &error))?;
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
	cache: &CacheFolder,
	now: Timestamp,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let result = Store::open(&cache.verdict())
		.size()
		.map_err(|error| Failure::at(&cache.verdict(), &error))?;
	let mut row_list = vec![vec![
		Cell::new(path::file(&cache.verdict())),
		Cell::new(size(result.byte_count)),
	]];
	for repository in CachedRepository::list(cache) {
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
	screen.table(&row_list)?;
	Ok(Exit::Ok)
}

fn elapsed(now: Timestamp, used: SystemTime) -> Duration {
	SystemTime::try_from(now)
		.unwrap_or(SystemTime::UNIX_EPOCH)
		.duration_since(used)
		.unwrap_or_default()
}
