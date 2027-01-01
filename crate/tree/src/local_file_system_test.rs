use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tempfile::TempDir;

use crate::listed_file::ListedFile;
use crate::local_file_system::{DeviceMap, is_on_local_file_system};
use crate::sight::Sight;
use crate::test_support::file;

#[test]
fn each_device_is_asked_once_with_a_place_on_it() {
	let place = TempDir::new().unwrap();
	let sight = Sight::of(&fs::metadata(place.path()).unwrap());
	let listed = |name: &str, device: u64| ListedFile {
		entry: file("1"),
		path: PathBuf::from(name),
		sight: Some(Sight { device, ..sight }),
	};
	let asked_list = Mutex::new(Vec::new());
	let mut device_map = DeviceMap::default();
	device_map.learn(
		Path::new("/root"),
		&[
			listed("a", 1),
			listed("b", 2),
			listed("c", 1),
			listed("d", 2),
		],
		&|asked| {
			asked_list.lock().unwrap().push(asked.to_path_buf());
			asked == Path::new("/root/a")
		},
	);
	assert_eq!(
		asked_list.into_inner().unwrap(),
		[Path::new("/root/a"), Path::new("/root/b")]
	);
	assert!(device_map.is_local(1));
	assert!(!device_map.is_local(2));
	assert!(!device_map.is_local(3));
	assert!(!device_map.is_all_local());
}

#[test]
fn proc_is_no_local_file_system() {
	assert!(!is_on_local_file_system(Path::new("/proc/self")));
	assert!(!is_on_local_file_system(Path::new("/absent")));
}
