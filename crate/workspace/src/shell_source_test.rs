use setting::{ShellSetting, ShellSource};

use crate::test_support::{PlainFolder, flake_setting, listed_key};

fn key(place: &PlainFolder, setting: &ShellSetting) -> String {
	listed_key(place, setting, &place.listing())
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
	let setting = flake_setting(None);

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
	let setting = flake_setting(None);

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
		..flake_setting(None)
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
	let setting = flake_setting(None);
	let other = flake_setting(Some("other"));
	let listing = place.listing();
	let before = listed_key(&place, &setting, &listing);

	assert_ne!(before, listed_key(&place, &other, &listing));
	let mut partial = place.listing();
	assert!(partial.untracked_set.insert("a.nix".into()));
	assert_ne!(before, listed_key(&place, &setting, &partial));
}

#[test]
fn shell_file_without_a_flake_is_the_shell_and_a_command_has_its_own_key() {
	let place = PlainFolder::new(&[("shell.nix", ""), ("mise.toml", ""), ("a.txt", "")]);
	let command = ShellSetting {
		source: Some(ShellSource::Command(vec!["mise".to_owned()])),
		..ShellSetting::default()
	};
	let alone = key(&place, &flake_setting(None));

	assert_ne!(alone, key(&place, &command));
	assert_read(&place, &command, "mise.toml", true);
	assert_read(&place, &command, "a.txt", false);
	assert_read(&place, &flake_setting(None), "shell.nix", true);
	place.write("flake.nix", "");
	assert_ne!(alone, key(&place, &flake_setting(None)));
}

#[test]
fn program_a_setting_wants_is_a_part_of_the_shell_that_reads_its_root() {
	let place = PlainFolder::new(&[
		("flake.nix", "{ src = ./.; }"),
		("check.toml", "extend = [\"dx/base.toml\"]\n"),
		("dx/base.toml", "preset = []\n"),
		("dx/other.toml", ""),
	]);
	let flake = flake_setting(None);
	let changes = |name: &str, text: &str| {
		let before = key(&place, &flake);
		place.write(name, text);
		key(&place, &flake) != before
	};

	assert!(changes("dx/base.toml", "preset = [\"shfmt\"]\n"));
	assert!(!changes(
		"dx/base.toml",
		"# why\npreset = [\"shfmt\"]\ntimeout = \"3m\"\n"
	));
	assert!(!changes("dx/other.toml", "preset = [\"shfmt\"]\n"));
	assert!(changes(
		"check.toml",
		"extend = [\"dx/base.toml\"]\npreset = [\"typos\"]\n"
	));
	assert!(changes("check.toml", "preset = [\"typos\"]\n"));

	let command = ShellSetting {
		source: Some(ShellSource::Command(vec!["direnv".to_owned()])),
		..ShellSetting::default()
	};
	assert_read(&place, &command, "check.toml", true);

	let mut partial = place.listing();
	assert!(partial.untracked_set.insert("check.toml".into()));
	let unseen = listed_key(&place, &flake, &partial);
	place.write("check.toml", "preset = [\"shfmt\"]\n");
	let mut other = place.listing();
	assert!(other.untracked_set.insert("check.toml".into()));
	assert_eq!(listed_key(&place, &flake, &other), unseen);
}

#[test]
fn preset_is_no_part_of_the_environment_of_a_tool_without_nix() {
	let place = PlainFolder::new(&[("mise.toml", ""), ("check.toml", "")]);
	let command = ShellSetting {
		source: Some(ShellSource::Command(vec!["mise".to_owned()])),
		..ShellSetting::default()
	};
	let before = key(&place, &command);
	place.write("check.toml", "preset = [\"shfmt\"]\n");
	assert_eq!(key(&place, &command), before);
}
