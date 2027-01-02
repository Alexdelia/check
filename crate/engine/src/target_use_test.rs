use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use workspace::CacheFolder;

use crate::target_use::TargetUse;

const DAY: Duration = Duration::from_hours(24);

fn kept_list(top: &TempDir, use_list: &[(&str, &str, u32)]) -> Vec<String> {
	let family = top.path().join("target/check/lint");
	let now = SystemTime::UNIX_EPOCH
		.checked_add(DAY.checked_mul(20_000).unwrap())
		.unwrap();
	let repository = CacheFolder::new(top.path().join("cache")).repository(top.path());
	for (environment, check, age) in use_list {
		let target_dir = family.join(environment);
		TargetUse {
			check,
			repository: &repository,
			target_dir: &target_dir,
		}
		.begun(now)
		.unwrap();
		let mark = target_dir.join(".check-use").join(check.replace('/', "+"));
		File::open(mark)
			.unwrap()
			.set_modified(now.checked_sub(DAY.checked_mul(*age).unwrap()).unwrap())
			.unwrap();
	}
	TargetUse {
		check: "now",
		repository: &repository,
		target_dir: &family.join("now"),
	}
	.begun(now)
	.unwrap();
	name_list(&family)
}

fn name_list(folder: &Path) -> Vec<String> {
	let mut name_list: Vec<String> = fs::read_dir(folder)
		.unwrap()
		.map(|entry| entry.unwrap().file_name().into_string().unwrap())
		.collect();
	name_list.sort_unstable();
	name_list
}

#[test]
fn folder_stays_while_a_check_used_it_last_and_lately() {
	for (use_list, expected) in [
		(vec![("a", "clippy", 1)], vec!["a", "now"]),
		(vec![("a", "clippy", 15)], vec!["now"]),
		(
			vec![("a", "clippy", 3), ("b", "clippy", 2), ("c", "clippy", 1)],
			vec!["b", "c", "now"],
		),
		(
			vec![
				("a", "clippy", 3),
				("a", "part/rustdoc", 3),
				("b", "clippy", 2),
				("c", "clippy", 1),
			],
			vec!["a", "b", "c", "now"],
		),
	] {
		let top = TempDir::new().unwrap();
		assert_eq!(kept_list(&top, &use_list), expected, "{use_list:?}");
		let ignored = fs::read_to_string(top.path().join("target/check/.gitignore"));
		assert_eq!(ignored.unwrap(), "*\n");
	}
}
