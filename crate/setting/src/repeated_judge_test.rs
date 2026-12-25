use crate::FILE_NAME;
use crate::test_support::sample_load::load_repository;

fn warning_list(setting: &str) -> Vec<String> {
	load_repository(&[(FILE_NAME, setting)])
		.unwrap()
		.warning_list
}

#[test]
fn format_judged_twice_is_told() {
	assert_eq!(
		warning_list("preset = [\"biome\", \"biome-format\"]\n"),
		["'biome-format' judges again what 'biome' judges, format included: remove 'biome-format'"]
	);
}

#[test]
fn format_of_other_files_is_no_repetition() {
	for setting in [
		"preset = [\"biome\"]\n",
		"preset = [\"biome-format\"]\n",
		"preset = [\"biome\"]\n[check.biome-format]\nfile = [\"*.css\"]\n",
		"preset = [\"biome\"]\n[check.biome-format]\nenable = false\n",
		"preset = [\"biome\"]\n[check.biome-format]\ndirectory = \"web\"\n",
	] {
		assert_eq!(warning_list(setting), Vec::<String>::new(), "{setting}");
	}
}
