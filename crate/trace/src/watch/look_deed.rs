use std::fs;
use std::io;

use launcher::{Follow, Place};
use rustix::fs::{Mode, StatVfsMountFlags, getxattr_query, statvfs};
use rustix::process::{getegid, geteuid};

use crate::byte_path::{is_absolute, path_buf};
use crate::interpreter::interpreter_name;
use crate::name_table::NameTable;
use crate::path_use::Moment;
use crate::watch::caller::Caller;
use crate::watch::changed::Changed;
use crate::watch::finding::{Finding, Listing};
use crate::watch::target::Target;
use crate::watch::test_start::tell_test_call;
use crate::watch::thing::{Thing, stamp_at};

const CAPABILITY: &str = "security.capability";
const LONGEST_CHAIN: usize = 6;
const POSITION: &str = "pos:";

pub(crate) fn entered(caller: &mut Caller<'_>, place: Place) -> io::Result<()> {
	if let Some(mut target) = caller.target(place, true)? {
		target.wants_folder = true;
		if let Some(real) = target.usable_thing().and_then(|thing| thing.real.clone()) {
			caller.tell(Finding::Folder(real));
		}
		looked_at(caller, &target, true);
	}
	Ok(())
}

pub(crate) fn executed(caller: &mut Caller<'_>, place: Place, follow: Follow) -> io::Result<()> {
	let follows = follow.is_wanted(&caller.argument_list);
	let Some(target) = caller.target_or_descriptor(place, follows)? else {
		return Ok(());
	};
	if let Some(thing) = target.usable_thing() {
		if has_privilege(thing) {
			caller.tell(Finding::Changed(Changed::Privilege(path_buf(
				target.name(),
			))));
		}
		tell_test_call(caller, &target, place);
		caller.note_target(&target, Moment::Read, follows);
		return interpreted(caller, &target, place);
	}
	looked_at(caller, &target, follows);
	Ok(())
}

pub(crate) fn has_privilege(thing: &Thing) -> bool {
	let Some(program) = thing.real.clone().map(path_buf) else {
		return false;
	};
	let changes_user = thing.mode.contains(Mode::SUID) && thing.owner != geteuid().as_raw();
	let changes_group =
		thing.mode.contains(Mode::SGID | Mode::XGRP) && thing.group != getegid().as_raw();
	(changes_user || changes_group || getxattr_query(&program, CAPABILITY).is_ok())
		&& !statvfs(&program).is_ok_and(|found| found.f_flag.contains(StatVfsMountFlags::NOSUID))
}

fn interpreted(caller: &mut Caller<'_>, script: &Target, place: Place) -> io::Result<()> {
	let mut program = script.file();
	for _ in 0..LONGEST_CHAIN {
		let Some(name) = program.map_or(Ok(None), |path| interpreter_name(&path_buf(path)))? else {
			break;
		};
		let Some(target) = caller.target_named(&name)? else {
			break;
		};
		if target.usable_thing().is_none() {
			looked_at(caller, &target, true);
			break;
		}
		tell_test_call(caller, &target, place);
		caller.note_target(&target, Moment::Read, true);
		program = target.file();
	}
	Ok(())
}

pub(crate) fn listed(caller: &mut Caller<'_>) -> io::Result<()> {
	let place = Place {
		folder: Some(0),
		path: 0,
	};
	if let Some(folder) = caller.folder(place)?.filter(|path| is_absolute(path)) {
		if let Some(stamp) = stamp_at(&folder) {
			caller.tell(Finding::Seen(folder.clone(), stamp));
		}
		if caller.part_view.is_some() {
			let descriptor = caller.descriptor(0);
			caller.tell(Finding::Listed(Listing {
				descriptor,
				folder: folder.clone(),
				is_begun: is_at_the_start(caller.thread, descriptor),
			}));
		}
		if let Ok(found) = NameTable::of(&path_buf(folder.clone())) {
			caller.tell(Finding::Listing(folder.clone(), found));
		}
		caller.note(folder, Moment::List, true);
	}
	Ok(())
}

fn is_at_the_start(thread: u32, descriptor: i32) -> bool {
	fs::read_to_string(format!("/proc/{thread}/fdinfo/{descriptor}"))
		.ok()
		.and_then(|text| {
			text.lines()
				.next()?
				.strip_prefix(POSITION)?
				.trim()
				.parse()
				.ok()
		})
		.is_none_or(|position: u64| position == 0)
}

pub(crate) fn looked(caller: &mut Caller<'_>, place: Place, follow: Follow) -> io::Result<()> {
	let follows = follow.is_wanted(&caller.argument_list);
	if let Some(target) = caller.target(place, follows)? {
		looked_at(caller, &target, follows);
	}
	Ok(())
}

pub(crate) fn looked_at(caller: &mut Caller<'_>, target: &Target, follows: bool) {
	if let Some(moment) = target.moment_without() {
		caller.note_target(target, moment, follows);
	}
}
