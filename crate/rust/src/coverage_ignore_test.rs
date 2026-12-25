use crate::coverage_ignore::ignore_pattern;
use crate::test_support::Project;

const BASE: &str = r"/rustc/([0-9a-f]+|[0-9]+\.[0-9]+\.[0-9]+)/|^/w\.x(/.*)?/((tests|examples|benches)/|(tests\.rs|[0-9a-zA-Z_-]+[_-]tests\.rs)$)|^TARGET($|/)|^/nix/store/";

fn pattern(env_list: &[(&str, &str)]) -> String {
	pattern_of("/w.x", env_list)
}

fn pattern_of(workspace: &str, env_list: &[(&str, &str)]) -> String {
	let mut project = Project::new();
	project.env_list = env_list
		.iter()
		.map(|(name, value)| (name.into(), value.into()))
		.collect();
	let target = project.path("target").to_string_lossy().replace('.', r"\.");
	project.with_request(|request| ignore_pattern(request, workspace).replace(&target, "TARGET"))
}

#[test]
fn same_files_as_cargo_llvm_cov_are_left_out() {
	assert_eq!(
		pattern(&[("HOME", "/home/me")]),
		format!(r"{BASE}|^/home/me/\.cargo/(registry|git)/|^/home/me/\.rustup/toolchains($|/)")
	);
	assert_eq!(
		pattern(&[("HOME", "/h"), ("CARGO_HOME", "/c+"), ("RUSTUP_HOME", "/r")]),
		format!(r"{BASE}|^/c\+/(registry|git)/|^/r/toolchains($|/)")
	);
	assert_eq!(pattern(&[]), BASE);
}

#[test]
fn vendored_source_in_the_nix_store_is_left_out_but_never_the_project() {
	assert!(pattern(&[]).ends_with("|^/nix/store/"));
	assert!(!pattern_of("/nix/store/abc-source", &[]).contains("|^/nix/store/|"));
	assert!(!pattern_of("/nix/store/abc-source", &[]).ends_with("|^/nix/store/"));
}
