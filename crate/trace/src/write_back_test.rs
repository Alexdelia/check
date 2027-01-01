use std::fs;
use std::time::Duration;

use tempfile::TempDir;

use crate::write_back::{NEVER, written_back_after};

#[test]
fn distance_follows_the_machine_and_is_never_shorter_than_3_minutes() {
	for (expire, interval, expected) in [
		("3000\n", "500\n", Duration::from_secs(180)),
		("6000\n", "6001\n", Duration::from_millis(180_020)),
		("360000\n", "500\n", Duration::from_secs(3_610)),
		("3000\n", "60000\n", Duration::from_secs(1_230)),
		("3000\n", "0\n", NEVER),
		("3000\n", "", NEVER),
		("x\n", "500\n", NEVER),
	] {
		let folder = TempDir::new().unwrap();
		fs::write(folder.path().join("dirty_expire_centisecs"), expire).unwrap();
		fs::write(folder.path().join("dirty_writeback_centisecs"), interval).unwrap();
		let distance = written_back_after(folder.path());
		assert_eq!(distance, expected, "{expire} {interval}");
	}
	assert_eq!(written_back_after(TempDir::new().unwrap().path()), NEVER);
}
