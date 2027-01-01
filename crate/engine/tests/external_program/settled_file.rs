use std::fs::{self, Metadata};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::time::Duration;

use capture::{Call, Capture as _, System};

const SETTLES_AFTER: Duration = Duration::from_millis(110);

pub(crate) fn settle(folder_list: &[&Path], probe: &Path) {
	fs::write(probe, "").unwrap();
	let now = change_time(&fs::metadata(probe).unwrap());
	let is_young = folder_list
		.iter()
		.flat_map(|folder| fs::read_dir(folder).unwrap())
		.filter_map(|entry| fs::symlink_metadata(entry.unwrap().path()).ok())
		.any(|metadata| now.saturating_sub(change_time(&metadata)) < SETTLES_AFTER);
	fs::remove_file(probe).unwrap();
	if is_young {
		let call = Call::new("sleep", probe.parent().unwrap())
			.argument(SETTLES_AFTER.as_secs_f64().to_string());
		assert!(System.run(&call).unwrap().passed());
	}
}

fn change_time(metadata: &Metadata) -> Duration {
	Duration::new(
		metadata.ctime().try_into().unwrap(),
		metadata.ctime_nsec().try_into().unwrap(),
	)
}
