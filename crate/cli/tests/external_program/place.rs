use std::os::unix::fs::symlink;

use crate::project::{Project, SETTING, ended};

#[test]
fn a_name_is_known_by_the_setting_file_of_the_target() {
	let project = Project::sample();
	project.write("check.toml", &SETTING.replace("check.word", "check.other"));
	assert_eq!(project.check(&["other"]).code, Some(0_i32));
	assert_eq!(project.check(&["word"]).code, Some(64_i32));
	for target in [["--commit", "HEAD"].as_slice(), &["--staged"]] {
		let known = project.check(&[target, &["word"]].concat());
		assert_eq!(known.code, Some(0_i32), "{target:?}: {known:?}");
		let unknown = project.check(&[target, &["other"]].concat());
		assert_eq!(unknown.code, Some(64_i32), "{target:?}: {unknown:?}");
	}
	let nowhere = project.check(&["--commit", "nowhere", "word"]);
	assert_eq!(nowhere.code, Some(64_i32), "{nowhere:?}");
	assert!(nowhere.error.contains("nowhere"), "{nowhere:?}");
}

#[test]
fn a_file_is_found_through_a_link_and_a_parent_folder() {
	let project = Project::sample();
	project.write("sub/a.txt", "x\n");
	let link = project.outside("link");
	symlink(project.root(), &link).expect("no link");
	for (directory, name) in [
		(project.root().join("sub"), "../data.txt"),
		(link.join("sub"), "a.txt"),
		(link.clone(), "./data.txt"),
	] {
		let found = ended(project.command(&directory).args(["--file", name]));
		assert_eq!(found.code, Some(0_i32), "{directory:?} {name}: {found:?}");
	}
	for name in ["data.txt", "sub/a.txt"] {
		let absolute = link.join(name).display().to_string();
		let found = project.check(&["--file", &absolute]);
		assert_eq!(found.code, Some(0_i32), "{found:?}");
	}
}

#[test]
fn a_folder_without_git_is_found_from_below() {
	let project = Project::bare(&[
		("check.toml", "preset = [\"final-newline\"]\n"),
		("sub/a.txt", "x\n"),
	]);
	let below = project.root().join("sub");
	let list = ended(project.command(&below).arg("list"));
	assert!(list.output.starts_with("final-newline"), "{list:?}");
	assert_eq!(ended(&mut project.command(&below)).code, Some(0_i32));
	let doctor = ended(project.command(&below).arg("doctor"));
	assert_eq!(doctor.code, Some(0_i32), "{doctor:?}");
}

#[test]
fn a_bare_repository_has_no_check_to_run() {
	let project = Project::sample();
	let remote = project.outside("bare");
	let remote_name = remote.to_str().expect("not text");
	project.git(&["clone", "--quiet", "--bare", ".", remote_name]);
	let refused = ended(&mut project.command(&remote));
	assert_eq!(refused.code, Some(64_i32), "{refused:?}");
	assert!(
		refused.error.contains("run check in a checkout"),
		"{refused:?}"
	);
}
