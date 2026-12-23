use std::fs::{self, File, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::{SeedReport, seed_target};

const UNIT: &str = "00112233445566ff";

struct Target {
	folder: TempDir,
}

impl Target {
	fn library(&self, package: &str, source: &str) {
		self.library_in("debug", package, source);
	}

	fn library_in(&self, profile: &str, package: &str, source: &str) {
		let unit = format!("from/{profile}/build/{package}/{UNIT}");
		self.write(&format!("{unit}/fingerprint/invoked.timestamp"), "");
		self.write(&format!("{unit}/fingerprint/lib-{package}"), "hash");
		self.write(&format!("{unit}/out/lib{package}.rlib"), "code");
		self.write(
			&format!("{unit}/out/{package}.d"),
			&format!("lib{package}.rlib: {source}\n\n{source}:\n# env-dep:OUT_DIR=x\n"),
		);
	}

	fn name_list(&self, folder: &str) -> Vec<String> {
		let mut name_list = Vec::new();
		collect(&self.path(folder), Path::new(""), &mut name_list);
		name_list.sort();
		name_list
	}

	fn new() -> Self {
		let target = Self {
			folder: TempDir::new().unwrap(),
		};
		target.write("from/.rustc_info.json", "{}");
		target.write("from/CACHEDIR.TAG", "tag");
		target.library("far", "/home/me/.cargo/registry/src/i/far-1/src/lib.rs");
		target
	}

	fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	fn script(&self, package: &str, stdout: &str) {
		let unit = format!("from/debug/build/{package}/{UNIT}");
		self.write(&format!("{unit}/fingerprint/run-build-script"), "hash");
		self.write(&format!("{unit}/run/stdout"), stdout);
		self.write(&format!("{unit}/run/root-output"), "/first/out");
		self.write(&format!("{unit}/out/generated.rs"), "code");
	}

	fn seed(&self) -> Option<SeedReport> {
		seed_target(
			&self.path("from"),
			&self.path("to"),
			&["mine".to_owned(), "other-mine".to_owned()],
		)
		.unwrap()
	}

	fn seeded_package_list(&self) -> Vec<String> {
		let _: Option<SeedReport> = self.seed();
		let mut package_list: Vec<String> = self
			.name_list("to/debug/build")
			.into_iter()
			.map(|name| name.split('/').next().unwrap().to_owned())
			.collect();
		package_list.dedup();
		package_list
	}

	fn write(&self, name: &str, content: &str) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
}

fn collect(root: &Path, inside: &Path, name_list: &mut Vec<String>) {
	let Ok(entry_list) = fs::read_dir(root.join(inside)) else {
		return;
	};
	for entry in entry_list {
		let name = inside.join(entry.unwrap().file_name());
		if root.join(&name).is_dir() {
			collect(root, &name, name_list);
		} else {
			name_list.push(name.to_string_lossy().into_owned());
		}
	}
}

#[test]
fn units_of_foreign_packages_are_copied_with_their_times() {
	let target = Target::new();
	target.library("mine", "src/lib.rs");
	target.write("from/debug/mine", "program");
	target.write("from/debug/incremental/x", "state");
	let library = format!("debug/build/far/{UNIT}/out/libfar.rlib");
	let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
	File::options()
		.write(true)
		.open(target.path(&format!("from/{library}")))
		.unwrap()
		.set_modified(old)
		.unwrap();
	let report = target.seed().unwrap();
	assert_eq!((report.package, report.unit, report.file), (1, 1, 4));
	assert_eq!(
		report.byte,
		["fingerprint/lib-far", "out/libfar.rlib", "out/far.d"]
			.map(
				|name| fs::metadata(target.path(&format!("to/debug/build/far/{UNIT}/{name}")))
					.unwrap()
					.len()
			)
			.iter()
			.sum::<u64>()
	);
	assert_eq!(
		target.name_list("to"),
		[
			".rustc_info.json",
			"CACHEDIR.TAG",
			&format!("debug/build/far/{UNIT}/fingerprint/invoked.timestamp"),
			&format!("debug/build/far/{UNIT}/fingerprint/lib-far"),
			&format!("debug/build/far/{UNIT}/out/far.d"),
			&library,
		]
	);
	assert_eq!(
		fs::metadata(target.path(&format!("to/{library}")))
			.unwrap()
			.modified()
			.unwrap(),
		old
	);
	assert_eq!(fs::read_dir(target.folder.path()).unwrap().count(), 2);
}

#[test]
fn every_profile_and_platform_is_seeded() {
	let target = Target::new();
	for profile in ["release", "x86_64-unknown-linux-gnu/debug"] {
		target.library_in(profile, "far", "/c/registry/src/i/far/src/lib.rs");
	}
	assert_eq!(target.seed().unwrap().unit, 3);
}

#[test]
fn package_whose_sources_can_change_is_left_out() {
	let target = Target::new();
	target.library("beside", "/home/me/beside/src/lib.rs");
	target.library("git", "/home/me/.cargo/git/checkouts/x/1/src/lib.rs");
	target.library("mine", "src/lib.rs");
	target.library("renamed", "crate/renamed/src/lib.rs");
	target.library("vendored", "/nix/store/x-vendor/far/src/lib.rs");
	target.library(
		"generated",
		&format!("/earlier/target/debug/build/x/{UNIT}/out/a.rs"),
	);
	assert_eq!(
		target.seeded_package_list(),
		["far", "generated", "git", "vendored"]
	);
}

#[test]
fn build_script_that_hands_out_its_folder_is_left_out() {
	let target = Target::new();
	target.script(
		"plain",
		"cargo:rustc-env=A=1\ncargo:rerun-if-changed=build.rs\n",
	);
	target.script("moved", "cargo:rustc-env=PLACE=/first/out/x\n");
	assert_eq!(target.seeded_package_list(), ["far", "plain"]);
}

#[test]
fn unit_that_is_being_built_is_left_out() {
	let target = Target::new();
	target.write(&format!("from/debug/build/busy/{UNIT}/fingerprint/x"), "");
	target.write("from/debug/build/unknown/readme", "");
	assert_eq!(target.seeded_package_list(), ["far"]);
}

#[test]
fn links_are_kept_as_links() {
	let target = Target::new();
	symlink(
		"libfar.rlib",
		target.path(&format!("from/debug/build/far/{UNIT}/out/link")),
	)
	.unwrap();
	assert!(target.seed().is_some());
	assert_eq!(
		fs::read_link(target.path(&format!("to/debug/build/far/{UNIT}/out/link"))).unwrap(),
		Path::new("libfar.rlib")
	);
}

#[test]
fn used_target_is_not_touched() {
	let target = Target::new();
	target.write("to/debug/x", "");
	assert_eq!(target.seed(), None);
	assert_eq!(target.name_list("to"), ["debug/x"]);
}

#[test]
fn empty_target_is_seeded() {
	let target = Target::new();
	fs::create_dir_all(target.path("to")).unwrap();
	assert!(target.seed().is_some());
	assert_ne!(target.name_list("to"), [""; 0]);
}

#[test]
fn unusable_source_seeds_nothing() {
	let missing = Target::new();
	fs::remove_dir_all(missing.path("from")).unwrap();
	let old_layout = Target::new();
	old_layout.write("from/debug/deps/libfar.rlib", "");
	let empty = Target::new();
	fs::remove_dir_all(empty.path("from/debug")).unwrap();
	let only_member = Target::new();
	only_member.library("mine", "src/lib.rs");
	fs::remove_dir_all(only_member.path("from/debug/build/far")).unwrap();
	for target in [missing, old_layout, empty, only_member] {
		assert_eq!(target.seed(), None);
		assert!(!target.path("to").exists());
		assert!(
			target
				.name_list("")
				.iter()
				.all(|name| !name.starts_with(".to"))
		);
	}
	assert_eq!(
		seed_target(Path::new("/no/target"), Path::new("/"), &[]).unwrap(),
		None
	);
}

#[test]
fn copy_that_was_interrupted_is_removed_and_one_that_runs_is_not_disturbed() {
	let target = Target::new();
	target.write(&format!(".to.seed-{number}/x", number = u32::MAX), "");
	assert!(target.seed().is_some());
	assert_eq!(fs::read_dir(target.folder.path()).unwrap().count(), 2);
	fs::remove_dir_all(target.path("to")).unwrap();
	target.write(&format!(".to.seed-{number}/x", number = process::id()), "");
	target.write(".to.seed-1/x", "");
	assert_eq!(target.seed(), None);
	assert!(target.path(".to.seed-1/x").exists());
	assert!(!target.path("to").exists());
}

#[test]
fn unreadable_file_ends_the_copy_and_leaves_nothing() {
	let target = Target::new();
	fs::write(
		target.path(&format!("from/debug/build/far/{UNIT}/out/dead")),
		"",
	)
	.unwrap();
	symlink("/no/file", target.path("from/debug/x")).unwrap();
	let locked = target.path(&format!("from/debug/build/far/{UNIT}/out/dead"));
	fs::set_permissions(&locked, Permissions::from_mode(0o0)).unwrap();
	assert_eq!(
		seed_target(&target.path("from"), &target.path("to"), &[])
			.unwrap_err()
			.kind(),
		ErrorKind::PermissionDenied
	);
	assert_eq!(fs::read_dir(target.folder.path()).unwrap().count(), 1);
}
