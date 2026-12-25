use std::fs;

use super::config_file::config_file;
use crate::test_support::sample_repository::SampleRepository;

const CONFIG: &str = "[files]\nextend-exclude = [\"a\"]\n";

fn sample() -> SampleRepository {
	SampleRepository::new(&[("dx/typos.toml", CONFIG)], &[])
}

fn stored(sample: &SampleRepository, text: &str) -> String {
	let store = sample.outside("nix/store");
	fs::create_dir_all(&store).expect("no folder");
	let path = store.join("hash-typos.toml");
	fs::write(&path, text).expect("no file");
	path.to_str().expect("not text").to_owned()
}

#[test]
fn a_tracked_file_is_named_by_its_path() {
	let sample = sample();
	for given in ["dx/typos.toml", "./dx/typos.toml"] {
		assert_eq!(
			config_file(&sample.view, given),
			Ok(Some("dx/typos.toml".to_owned()))
		);
	}
	let refusal = config_file(&sample.view, "gone.toml").expect_err("accepted");
	assert!(refusal.contains("gone.toml"), "{refusal}");
}

#[test]
fn a_store_copy_is_named_by_the_tracked_file_it_came_from() {
	let sample = sample();
	let path = stored(&sample, CONFIG);
	assert_eq!(
		config_file(&sample.view, &path),
		Ok(Some("dx/typos.toml".to_owned()))
	);
}

#[test]
fn a_store_file_that_says_nothing_is_no_config() {
	let sample = sample();
	let path = stored(&sample, "[files]\n");
	assert_eq!(config_file(&sample.view, &path), Ok(None));
}

#[test]
fn a_store_file_of_its_own_is_refused() {
	let sample = sample();
	let path = stored(&sample, "[files]\nextend-exclude = [\"b\"]\n");
	let refusal = config_file(&sample.view, &path).expect_err("accepted");
	assert!(!refusal.is_empty(), "{path}");
}
