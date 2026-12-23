use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use tempfile::TempDir;

use crate::removal::{emptied, removed, unlocked};

fn mode(path: &Path) -> u32 {
	fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn what_is_not_there_is_already_removed() {
	let place = TempDir::new().unwrap();
	let file = place.path().join("file");
	fs::write(&file, "1").unwrap();
	removed(&place.path().join("gone")).unwrap();
	removed(&file.join("below")).unwrap();
	removed(&file).unwrap();
	assert!(!file.exists());
}

#[test]
fn symlink_is_never_followed() {
	let place = TempDir::new().unwrap();
	let outside = place.path().join("outside");
	fs::create_dir_all(&outside).unwrap();
	fs::write(outside.join("kept"), "1").unwrap();
	fs::set_permissions(&outside, fs::Permissions::from_mode(0o500)).unwrap();
	let folder = place.path().join("folder");
	let locked = folder.join("locked");
	fs::create_dir_all(&locked).unwrap();
	symlink(&outside, folder.join("link")).unwrap();
	fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
	unlocked(&folder).unwrap();
	assert_eq!(mode(&locked), 0o700);
	assert_eq!(mode(&outside), 0o500);
	removed(&folder.join("link")).unwrap();
	assert!(outside.join("kept").exists());
	fs::set_permissions(&outside, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn emptied_is_a_real_folder_without_content() {
	let place = TempDir::new().unwrap();
	let outside = place.path().join("outside");
	fs::create_dir_all(&outside).unwrap();
	let folder = place.path().join("folder");
	symlink(&outside, &folder).unwrap();
	for content in [None, Some("leftover")] {
		if let Some(name) = content {
			fs::write(folder.join(name), "1").unwrap();
		}
		emptied(&folder).unwrap();
		assert!(fs::symlink_metadata(&folder).unwrap().is_dir());
		assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
	}
}
