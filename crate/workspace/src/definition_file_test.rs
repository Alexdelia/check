use std::path::Path;

use crate::definition_file::is_definition;

#[test]
fn file_a_tool_reads_or_the_command_names_defines_the_environment() {
	let word_list = ["./dx/enter", "--with", "tool.list"].map(str::to_owned);
	for (path, expected) in [
		(".envrc", true),
		("sub/mise.toml", true),
		(".mise/config.toml", true),
		(".flox/env/manifest.toml", true),
		("dx/enter", true),
		("tool.list", true),
		("dx/shell.nix", true),
		("poetry.lock", true),
		("sub/Pipfile.lock", true),
		("Pipfile", true),
		(".fvmrc", true),
		("uv.lock", true),
		("gems.lock.json", true),
		("conda-lock.yml", true),
		("package-lock.json", true),
		("poetry.toml", true),
		("requirements.txt", true),
		("requirements-dev.txt", true),
		("requirements.md", false),
		("Cargo.lock", false),
		("sub/pubspec.lock", false),
		("src/file-lock.rs", false),
		("src/lock.rs", false),
		("lock", false),
		("dx/other", false),
		("src/main.rs", false),
		("README.md", false),
	] {
		assert_eq!(
			is_definition(&word_list, Path::new(path)),
			expected,
			"{path}"
		);
	}
}
