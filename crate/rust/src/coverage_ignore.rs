use std::path::PathBuf;

use crate::TestRequest;

const HOME_VARIABLE: &str = "HOME";
const NIX_STORE: &str = "/nix/store/";
const SPECIAL: &str = r"\.+*?()|[]{}^$";
const STANDARD_LIBRARY: &str = r"/rustc/([0-9a-f]+|[0-9]+\.[0-9]+\.[0-9]+)/";
const TEST_SOURCE: &str =
	r"(/.*)?/((tests|examples|benches)/|(tests\.rs|[0-9a-zA-Z_-]+[_-]tests\.rs)$)";

pub(crate) fn ignore_pattern(request: &TestRequest<'_>, workspace: &str) -> String {
	let project = format!("^{root}{TEST_SOURCE}", root = escaped(workspace));
	let target = format!(
		"^{target}($|/)",
		target = escaped(&request.target_dir.to_string_lossy())
	);
	let registry = home_folder(request, "CARGO_HOME", ".cargo").map(|home| {
		format!(
			"^{home}/(registry|git)/",
			home = escaped(&home.to_string_lossy())
		)
	});
	let toolchain = home_folder(request, "RUSTUP_HOME", ".rustup").map(|home| {
		format!(
			"^{home}/toolchains($|/)",
			home = escaped(&home.to_string_lossy())
		)
	});
	[
		Some(STANDARD_LIBRARY.to_owned()),
		Some(project),
		Some(target),
		(!workspace.starts_with(NIX_STORE)).then(|| format!("^{NIX_STORE}")),
	]
	.into_iter()
	.chain([registry, toolchain])
	.flatten()
	.collect::<Vec<_>>()
	.join("|")
}

fn escaped(text: &str) -> String {
	text.chars()
		.flat_map(|character| {
			SPECIAL
				.contains(character)
				.then_some('\\')
				.into_iter()
				.chain([character])
		})
		.collect()
}

fn home_folder(request: &TestRequest<'_>, variable: &str, name: &str) -> Option<PathBuf> {
	request.variable(variable).map(PathBuf::from).or_else(|| {
		request
			.variable(HOME_VARIABLE)
			.map(PathBuf::from)
			.map(|home| home.join(name))
	})
}
