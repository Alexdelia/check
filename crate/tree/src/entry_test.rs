use crate::EntryKind;

#[test]
fn every_git_mode_has_its_kind() {
	for (mode, expected) in [
		("100644", Some(EntryKind::File)),
		("100664", Some(EntryKind::File)),
		("100755", Some(EntryKind::Executable)),
		("120000", Some(EntryKind::Symlink)),
		("160000", Some(EntryKind::Submodule)),
		("040000", None),
		("000000", None),
		("", None),
	] {
		assert_eq!(EntryKind::from_mode(mode.as_bytes()), expected, "{mode}");
	}
}

#[test]
fn files_and_executables_are_regular() {
	assert!(EntryKind::File.is_regular());
	assert!(EntryKind::Executable.is_regular());
	assert!(!EntryKind::Symlink.is_regular());
	assert!(!EntryKind::Submodule.is_regular());
}
