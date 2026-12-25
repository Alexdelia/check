use setting::ShellSetting;

use crate::shell_source::shell_key;
use crate::test_support::{PlainFolder, disk_view};

fn key(place: &PlainFolder, setting: &ShellSetting) -> String {
	shell_key(&disk_view(&place.root(), &place.listing()), setting).unwrap()
}

fn assert_read(place: &PlainFolder, setting: &ShellSetting, name: &str, is_read: bool) {
	let before = key(place, setting);
	place.write(name, "edited");
	assert_eq!(key(place, setting) != before, is_read, "{name}");
}

#[test]
fn file_named_by_a_nix_file_is_a_file_of_the_shell() {
	let place = PlainFolder::new(&[
		("flake.nix", "import ./dx/shell.nix # ./comment.txt"),
		("flake.lock", "{}"),
		("rust/rust-toolchain.toml", ""),
		(
			"dx/shell.nix",
			"[ ./tool.bash ../deny.toml ./script/${ name } ../../outside ../. ../module ]",
		),
		("dx/tool.bash", ""),
		("dx/script/a/b.bash", ""),
		("module/deep/x.txt", ""),
		("deny.toml", ""),
		("comment.txt", ""),
		("dx/other.txt", ""),
		("module.txt", ""),
		("sub/flake.lock", ""),
	]);
	let setting = ShellSetting::default();

	for name in [
		"flake.lock",
		"rust/rust-toolchain.toml",
		"dx/tool.bash",
		"dx/script/a/b.bash",
		"dx/script/new.bash",
		"module/deep/x.txt",
		"deny.toml",
	] {
		assert_read(&place, &setting, name, true);
	}
	for name in [
		"comment.txt",
		"dx/other.txt",
		"module.txt",
		"sub/flake.lock",
		"new.txt",
	] {
		assert_read(&place, &setting, name, false);
	}
	assert_read(&place, &setting, "new.nix", true);
}

#[test]
fn link_leads_to_what_it_names() {
	let place = PlainFolder::new(&[
		("flake.nix", "[ ./one ./dx/tool ./loop/a ./away ]"),
		("shared/tool", ""),
		("two", ""),
		("three", ""),
	]);
	place.link("one", "two");
	place.link("dx", "shared");
	place.link("loop", "loop/b");
	place.link("away", "../../../gone");
	let setting = ShellSetting::default();

	assert_read(&place, &setting, "two", true);
	assert_read(&place, &setting, "shared/tool", true);
	assert_read(&place, &setting, "three", false);
}

#[test]
fn given_input_replaces_the_search_and_keeps_the_flake() {
	let place = PlainFolder::new(&[
		("flake.nix", "./a.txt"),
		("rust-toolchain", ""),
		("a.txt", ""),
		("b/c.txt", ""),
		("d.nix", ""),
	]);
	let setting = ShellSetting {
		input_list: vec!["/b/**".to_owned()],
		..ShellSetting::default()
	};

	assert_read(&place, &setting, "a.txt", false);
	assert_read(&place, &setting, "d.nix", false);
	assert_read(&place, &setting, "b/c.txt", true);
	assert_read(&place, &setting, "rust-toolchain", true);
	assert_read(&place, &setting, "flake.nix", true);
}

#[test]
fn attribute_and_untracked_file_change_what_nix_sees() {
	let place = PlainFolder::new(&[("flake.nix", ""), ("a.nix", "")]);
	let setting = ShellSetting::default();
	let other = ShellSetting {
		attribute: Some("other".to_owned()),
		..ShellSetting::default()
	};
	let root = place.root();
	let listing = place.listing();
	let key_of = |chosen: &ShellSetting, seen| shell_key(&disk_view(&root, seen), chosen).unwrap();
	let before = key_of(&setting, &listing);

	assert_ne!(before, key_of(&other, &listing));
	let mut partial = place.listing();
	assert!(partial.untracked_set.insert("a.nix".into()));
	assert_ne!(before, key_of(&setting, &partial));
}
