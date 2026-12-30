use std::fs;
use std::os::unix::fs::symlink;

use workspace::{
	FoundSetting, OpenError, OpenRequest, Opening, ProjectPlace, SettingRequest, Target,
};

use crate::sandbox::{PLAIN, Sandbox, typed};

fn found(sandbox: &Sandbox, request: &OpenRequest) -> Result<FoundSetting, OpenError> {
	let directory = &sandbox.caller.directory;
	let place = ProjectPlace::find(sandbox.capture, directory, &request.setting)?;
	FoundSetting::read(&place, directory, request)
}

fn request_list() -> Vec<OpenRequest> {
	let asked_list = [
		SettingRequest::default(),
		SettingRequest {
			variable: Some("dx/check.toml".into()),
			..SettingRequest::default()
		},
		typed("dx/check.toml", Target::Worktree).setting,
		typed("gone.toml", Target::Worktree).setting,
	];
	let target_list = [
		Target::Worktree,
		Target::Index(None),
		Target::Commit("HEAD".to_owned()),
	];
	asked_list
		.iter()
		.flat_map(|setting| {
			target_list.iter().map(|target| OpenRequest {
				setting: setting.clone(),
				target: target.clone(),
				..OpenRequest::default()
			})
		})
		.collect()
}

fn assert_same_answer(prepare: impl Fn(&Sandbox)) {
	for is_committed in [true, false] {
		let sandbox = Sandbox::new();
		sandbox.commit("first");
		prepare(&sandbox);
		if is_committed {
			sandbox.commit("second");
		}
		for request in request_list() {
			let read = found(&sandbox, &request)
				.map(|setting| (setting.file, setting.project.check_list[0].definition()));
			let run = sandbox.open(&request).map(|opening| {
				let Opening::Ready(workspace) = opening else {
					panic!("pinned: {request:?}");
				};
				let definition = workspace.project.check_list[0].definition();
				(workspace.setting, definition)
			});
			assert_eq!(read, run, "{is_committed} {request:?}");
		}
	}
}

#[test]
fn project_without_a_setting_is_told_the_same_way() {
	assert_same_answer(|sandbox| sandbox.write("a.txt", "a"));
}

#[test]
fn root_file_is_read_the_same_way() {
	assert_same_answer(|sandbox| sandbox.write("check.toml", PLAIN));
}

#[test]
fn broken_file_is_told_the_same_way() {
	assert_same_answer(|sandbox| sandbox.write("check.toml", "[check.a]\n"));
}

#[test]
fn nested_file_is_read_the_same_way() {
	assert_same_answer(|sandbox| sandbox.write("dx/check.toml", PLAIN));
}

#[test]
fn two_files_are_read_the_same_way() {
	assert_same_answer(|sandbox| {
		sandbox.write("check.toml", PLAIN);
		sandbox.write("dx/check.toml", PLAIN);
	});
}

#[test]
fn linked_file_is_read_the_same_way() {
	assert_same_answer(|sandbox| {
		sandbox.write("dx/check.toml", PLAIN);
		symlink("dx/check.toml", sandbox.root.join("check.toml")).unwrap();
	});
}

#[test]
fn dead_link_is_told_the_same_way() {
	assert_same_answer(|sandbox| {
		symlink("gone.toml", sandbox.root.join("check.toml")).unwrap();
	});
}

#[test]
fn folder_is_told_the_same_way() {
	assert_same_answer(|sandbox| sandbox.write("check.toml/check.toml", PLAIN));
}

#[test]
fn removed_file_is_told_the_same_way() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	fs::remove_file(sandbox.root.join("check.toml")).unwrap();
	let request = OpenRequest::default();

	assert_eq!(
		found(&sandbox, &request).unwrap_err(),
		sandbox.error(&request)
	);
}
