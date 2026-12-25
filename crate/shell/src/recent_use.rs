use std::fs::File;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

const REFRESH_AGE: Duration = Duration::from_hours(1);

pub(crate) fn note_use(path: &Path, now: SystemTime) {
	let _: Option<()> = refresh(path, now).ok();
}

fn refresh(path: &Path, now: SystemTime) -> io::Result<()> {
	let file = File::open(path)?;
	let used = file.metadata()?.modified()?;
	if now.duration_since(used).is_ok_and(|age| age <= REFRESH_AGE) {
		return Ok(());
	}
	file.set_modified(now)
}
