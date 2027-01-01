use rustix::fs::{StatVfsMountFlags, statvfs};
use trace::{Access, Changed, Report, Unseen};

use crate::project::Project;

const COMPILE: &str =
	"mkdir -p ignored && cc -pthread -o ignored/way ignored/way.c && cp ignored/way folder/tool";
const GIVE_TO_ANOTHER_GROUP: &str = "own=$(id -g); for group in $(id -G); do test $group = $own || { chgrp $group folder/tool && chmod 2755 folder/tool && exit; }; done; exit 1";
const SOURCE: &str = include_str!("../fixture/hard_way.c");

fn project() -> Project {
	let project = Project::with_supervisor();
	project.write("ignored/way.c", SOURCE);
	project.write("folder/input", "good\n");
	assert!(project.passes(COMPILE));
	project
}

fn report_of(project: &Project, way: &str) -> Report {
	let captured = project.watched_program(&project.path("ignored/way"), &[way]);
	assert!(captured.passed(), "{way}: {captured:?}");
	project.report()
}

fn used(project: &Project, report: &Report, name: &str) -> Option<Access> {
	assert_eq!(report.trace, Ok(()));
	let trace = project.watched_trace();
	assert_eq!(trace.unseen_list, [], "{name}");
	trace.access_map.get(&project.path(name)).copied()
}

#[test]
fn every_way_to_reach_a_file_is_seen() {
	let project = project();
	for way in [
		"plain",
		"folder of another thread",
		"replaced by another thread",
		"clone3",
		"orphan",
		"beneath",
		"in root",
		"descriptor",
		"deleted folder",
		"end of a page",
		"own filter",
	] {
		let report = report_of(&project, way);
		assert_eq!(report.changed_list, [], "{way}");
		assert_eq!(
			used(&project, &report, "folder/input"),
			Some(Access::Read),
			"{way}"
		);
	}
}

#[test]
fn rare_way_to_look_is_seen() {
	let project = project();
	for way in ["fanotify_mark", "fspick", "mount_setattr"] {
		let report = report_of(&project, way);
		assert_eq!(
			used(&project, &report, "folder/input"),
			Some(Access::Stat),
			"{way}"
		);
	}
}

#[test]
fn program_started_by_its_descriptor_is_seen() {
	let project = project();
	let report = report_of(&project, "executed descriptor");
	assert_eq!(used(&project, &report, "folder/tool"), Some(Access::Read));
}

#[test]
fn path_too_long_to_be_named_is_told() {
	for way in ["far ahead", "far below"] {
		let project = project();
		report_of(&project, way).trace.unwrap();
		let trace = project.watched_trace();
		assert!(
			matches!(trace.unseen_list.as_slice(), [Unseen::NotFollowed(_), ..]),
			"{way}: {list:?}",
			list = trace.unseen_list
		);
	}
}

#[test]
fn what_the_tracer_changes_is_told() {
	let project = project();
	for (way, expected) in [
		("own tracer", Changed::Tracer),
		("own listener", Changed::Listener),
	] {
		let report = report_of(&project, way);
		assert_eq!(report.changed_list, [expected], "{way}");
		assert_eq!(
			used(&project, &report, "folder/input"),
			Some(Access::Read),
			"{way}"
		);
	}
}

#[test]
fn program_that_loses_the_group_of_its_file_is_told() {
	let project = project();
	let can_lose = project.passes(GIVE_TO_ANOTHER_GROUP);
	let tool = project.path("folder/tool");
	if can_lose
		&& !statvfs(&tool)
			.unwrap()
			.f_flag
			.contains(StatVfsMountFlags::NOSUID)
	{
		let captured = project.watched_program(&tool, &["nothing"]);
		assert!(captured.passed(), "{captured:?}");
		assert_eq!(project.report().changed_list, [Changed::Privilege(tool)]);
	}
}
