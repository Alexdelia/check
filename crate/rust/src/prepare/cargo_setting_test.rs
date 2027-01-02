use std::ffi::OsString;
use std::fs;
use std::iter::once;
use std::path::Path;

use tempfile::TempDir;

use crate::CargoSetting;

fn write(folder: &Path, name: &str, text: &str) {
	let path = folder.join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, text).unwrap();
}

fn read(folder: &Path, variable_list: &[(&str, &str)]) -> CargoSetting {
	let home = folder.join("home");
	let env_list: Vec<(OsString, OsString)> = once(("CARGO_HOME", home.to_str().unwrap()))
		.chain(variable_list.iter().copied())
		.map(|(name, value)| (name.into(), value.into()))
		.collect();
	CargoSetting::read(&folder.join("work/one"), &env_list)
}

#[test]
fn nearest_file_wins_key_by_key() {
	let folder = TempDir::new().unwrap();
	write(
		folder.path(),
		"home/config.toml",
		"[build]\nrustc-wrapper = \"/opt/bin/sccache\"\ntarget = \"far\"\n",
	);
	write(
		folder.path(),
		"work/.cargo/config",
		"[build]\ntarget = [\"near\", \"second\"]\n",
	);
	let found = read(folder.path(), &[]);

	assert_eq!(found.target_list, ["near", "second"]);
	assert!(found.compiles_in_a_cache());
}

#[test]
fn variable_wins_over_every_file() {
	let folder = TempDir::new().unwrap();
	write(
		folder.path(),
		"work/one/.cargo/config.toml",
		"[build]\nrustc-wrapper = \"sccache\"\ntarget = \"near\"\n",
	);
	let found = read(
		folder.path(),
		&[("CARGO_BUILD_TARGET", "asked"), ("RUSTC_WRAPPER", "")],
	);

	assert_eq!(found.target_list, ["asked"]);
	assert!(!found.compiles_in_a_cache());
}

#[test]
fn wrapper_of_another_kind_is_no_cache_and_a_broken_file_says_nothing() {
	let folder = TempDir::new().unwrap();
	write(folder.path(), "work/.cargo/config.toml", "[build\n");

	assert_eq!(read(folder.path(), &[]), CargoSetting::default());
	assert!(!read(folder.path(), &[("RUSTC_WRAPPER", "/bin/my-wrapper")]).compiles_in_a_cache());
}
