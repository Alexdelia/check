use crate::prepare::crate_failure::CrateFailure;

fn machine(cause: &str) -> CrateFailure {
	CrateFailure::Machine(cause.to_owned())
}

#[test]
fn last_cause_cargo_names_is_told() {
	assert_eq!(
		CrateFailure::of(
			"error: failed to get `itoa` as a dependency\n\nCaused by:\n  unable to update registry `crates-io`\n\nCaused by:\n  [6] Could not resolve hostname (Could not resolve host: index.crates.io)\n"
		),
		machine("Could not resolve host: index.crates.io")
	);
	assert_eq!(
		CrateFailure::of(
			"error: failed to create directory `/home/a/.cargo/registry`\n\nCaused by:\n  Permission denied (os error 13)\n"
		),
		machine("Permission denied (os error 13)")
	);
	assert_eq!(
		CrateFailure::of("error: failed to download `a v1.0.0`\n\nCaused by:\n"),
		machine("error: failed to download `a v1.0.0`")
	);
}

#[test]
fn old_lock_file_is_told_by_every_version_of_cargo() {
	for text in [
		"error: cannot update the lock file /a/Cargo.lock because --locked was passed to prevent this",
		"error: the lock file /a/Cargo.lock needs to be updated but --locked was passed to prevent this",
	] {
		assert_eq!(CrateFailure::of(text), CrateFailure::Behind);
	}
}

#[test]
fn mistake_in_a_manifest_is_no_failure_of_the_machine() {
	for text in [
		"error: failed to parse manifest at `/a/Cargo.toml`\n\nCaused by:\n  missing field `package`",
		"error: no matching package named `nothing` found\nlocation searched: crates.io index",
		"error: failed to get `gone` as a dependency\n\nCaused by:\n  failed to load source for dependency `gone`\n\nCaused by:\n  unable to update /a/gone\n\nCaused by:\n  No such file or directory (os error 2)",
	] {
		assert_eq!(CrateFailure::of(text), CrateFailure::Project, "{text}");
	}
}
