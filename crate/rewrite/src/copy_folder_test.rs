use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::Arc;

use verdict::Subject;

use crate::Reader;
use crate::test_support::answer::{copy_list, exit, rewritten};
use crate::test_support::format_case::{FormatCase, broken_message, file_list};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;

fn upper<'test>() -> ScriptedStep<'test> {
	ScriptedStep::new(|call| rewritten(call, <[u8]>::to_ascii_uppercase))
}

#[test]
fn tool_sees_the_judged_configuration_at_the_same_relative_place() {
	let project = Project::new(&[("sub/a.sh", "disk"), (".editorconfig", "disk")]);
	let above = project.root().with_file_name(".editorconfig");
	fs::write(&above, "above").unwrap();
	let disk = project.root().to_path_buf();
	let reader: Reader = Arc::new(move |path| {
		Ok(match path.to_str() {
			Some("sub/a.sh") => Some(b"judged".to_vec()),
			Some(".editorconfig") => Some(b"config".to_vec()),
			_ => fs::read(disk.join(path)).ok(),
		})
	});
	let mut case = FormatCase::copy(&["shfmt", "--root={root}"]);
	case.check.directory = "sub".into();
	case.companion_list = vec![".editorconfig".into(), "gone".into(), above];
	let step = ScriptedStep::new(|call| {
		let folder = call.directory();
		assert!(folder.starts_with(project.scratch()));
		assert_eq!(fs::read(folder.join("a.sh")).unwrap(), b"judged");
		assert_eq!(
			fs::read(folder.join("../.editorconfig")).unwrap(),
			b"config"
		);
		assert_eq!(
			fs::read(folder.join("../../.editorconfig")).unwrap(),
			b"above"
		);
		assert!(!folder.join("../gone").exists());
		let rooted = format!("--root={}", folder.parent().unwrap().display());
		assert_eq!(call.argv()[1], OsStr::new(&rooted));
		exit(0, "")
	});

	let rewrite = case.judge_with(&project, &step, &reader, &file_list(&["sub/a.sh"]));

	assert!(rewrite.judgment.passed());
	assert_eq!(step.count(), 1);
}

#[test]
fn run_that_touches_the_files_of_another_run_changes_nothing_there() {
	let name_list: Vec<String> = (0_u32..40).map(|number| format!("f{number:02}")).collect();
	let path_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	let file_list: Vec<(&str, &str)> = path_list.iter().map(|path| (*path, "A\n")).collect();
	let project = Project::new(&file_list);
	let step = ScriptedStep::new(|call| {
		let own_list = copy_list(call);
		for name in &name_list {
			let place = call.directory().join(name);
			if !own_list.contains(&place) {
				assert!(!place.exists());
				fs::write(place, "garbage").unwrap();
			}
		}
		exit(0, "")
	});

	let rewrite = FormatCase::copy(&["x"]).judge(&project, &step, &path_list);

	assert_eq!(step.count(), 4);
	assert!(rewrite.judgment.passed());
	assert_eq!(rewrite.judgment.passed_list.len(), 40);
	assert_eq!(project.name_list("").len(), 40);
}

#[test]
fn scratch_that_takes_no_file_is_told_and_the_tool_is_not_started() {
	let project = Project::new(&[("a", "a\n")]);
	fs::write(project.scratch(), "not a folder").unwrap();
	let step = upper();

	let rewrite = FormatCase::copy(&["x"]).judge(&project, &step, &["a"]);

	assert!(broken_message(&rewrite).starts_with("cannot make a private folder: "));
	assert_eq!(step.count(), 0);
}

#[test]
fn unreadable_configuration_is_told_and_the_tool_is_not_started() {
	let project = Project::new(&[("a", "a\n")]);
	let reader: Reader = Arc::new(|path| {
		if path == Path::new("a") {
			Ok(Some(b"a\n".to_vec()))
		} else {
			Err(ErrorKind::PermissionDenied.into())
		}
	});
	let mut case = FormatCase::copy(&["x"]);
	case.companion_list = vec![".x.toml".into()];
	let step = upper();

	let rewrite = case.judge_with(&project, &step, &reader, &file_list(&["a"]));

	assert_eq!(
		broken_message(&rewrite),
		"cannot read .x.toml: permission denied"
	);
	assert_eq!(step.count(), 0);
}

#[test]
fn any_name_is_copied() {
	let project = Project::new(&[]);
	let path_list: [&[u8]; 4] = [b"-a", b"b c", b"d\ne", b"\xff"];
	for name in path_list {
		project.write(OsStr::from_bytes(name), "a\n");
	}
	let subject_list = path_list.map(|name| Subject::File(OsStr::from_bytes(name).into()));

	let rewrite =
		FormatCase::copy(&["x"]).judge_with(&project, &upper(), &project.reader(), &subject_list);

	assert_eq!(rewrite.change_list.len(), path_list.len());
	for (change, name) in rewrite.change_list.iter().zip(path_list) {
		assert_eq!(change.path.as_os_str(), OsStr::from_bytes(name));
		assert_eq!(change.content, b"A\n");
	}
}

#[test]
fn program_of_the_project_can_start_in_the_copy() {
	let project = Project::new(&[("a", "a\n"), ("bin/tool", "tool"), ("bin/note", "note")]);
	fs::set_permissions(
		project.root().join("bin/tool"),
		Permissions::from_mode(0o755),
	)
	.unwrap();
	let mut case = FormatCase::copy(&["{root}/bin/tool"]);
	case.companion_list = vec!["bin/tool".into(), "bin/note".into()];
	let step = ScriptedStep::new(|call| {
		let mode = |name: &str| {
			let place = call.directory().join(name);
			fs::metadata(place).unwrap().permissions().mode() & 0o111
		};
		assert_ne!(mode("bin/tool"), 0);
		assert_eq!(mode("bin/note"), 0);
		exit(0, "")
	});

	let rewrite = case.judge(&project, &step, &["a"]);

	assert!(rewrite.judgment.passed());
	assert_eq!(step.count(), 1);
}
