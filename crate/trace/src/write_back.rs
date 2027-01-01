use std::fs;
use std::path::Path;
use std::time::Duration;

const CENTISECOND: Duration = Duration::from_millis(10);
const EXPIRE_FILE: &str = "dirty_expire_centisecs";
const INTERVAL_FILE: &str = "dirty_writeback_centisecs";
pub(crate) const NEVER: Duration = Duration::MAX;
pub(crate) const SETTING_FOLDER: &str = "/proc/sys/vm";
pub(crate) const SHORTEST_DISTANCE: Duration = Duration::from_mins(3);

fn configured_distance(folder: &Path) -> Option<Duration> {
	let expire = setting(folder, EXPIRE_FILE)?;
	let interval = setting(folder, INTERVAL_FILE).filter(|found| !found.is_zero())?;
	interval.checked_mul(2)?.checked_add(expire)
}

fn setting(folder: &Path, name: &str) -> Option<Duration> {
	let text = fs::read_to_string(folder.join(name)).ok()?;
	CENTISECOND.checked_mul(text.trim().parse().ok()?)
}

pub(crate) fn written_back_after(folder: &Path) -> Duration {
	configured_distance(folder).map_or(NEVER, |distance| distance.max(SHORTEST_DISTANCE))
}
