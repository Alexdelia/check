use std::io;

use launcher::{Follow, Place};

use crate::action::{Action, ActionKind};
use crate::path_log::Landing;
use crate::path_use::Moment;
use crate::watch::caller::Caller;
use crate::watch::doubt::{Doubt, Sign};
use crate::watch::finding::Finding;
use crate::watch::look_deed::looked_at;
use crate::watch::sight::{Sight, sight};
use crate::watch::target::Target;

const EXCHANGE: u64 = 2;
const NO_REPLACE: u64 = 1;

pub(crate) fn descriptor_mode_changed(caller: &mut Caller<'_>) -> io::Result<()> {
	if let Some(target) = caller.descriptor_target(0)? {
		mode_noted(caller, &target, true);
	}
	Ok(())
}

pub(crate) fn emptied(caller: &mut Caller<'_>, place: Place) -> io::Result<()> {
	let Some(target) = caller.target(place, true)? else {
		return Ok(());
	};
	let is_granted = target
		.usable_thing()
		.is_some_and(|thing| !thing.is_folder() && thing.may_be_written(caller.thread));
	if is_granted {
		caller.note_target(&target, Moment::Exist, true);
		caller.note_target(&target, Moment::Keep, true);
	} else {
		looked_at(caller, &target, true);
	}
	Ok(())
}

pub(crate) fn hard_linked(
	caller: &mut Caller<'_>,
	source_place: Place,
	target_place: Place,
) -> io::Result<()> {
	let source = caller.target_or_descriptor(source_place, false)?;
	let Some(target) = caller.target(target_place, false)? else {
		return Ok(());
	};
	let mut done = Vec::new();
	if let Some(from) = source {
		if from.thing().is_none() {
			looked_at(caller, &from, true);
			looked_at(caller, &target, false);
			return Ok(());
		}
		looked_at(caller, &from, true);
		done.push(Action::note(from.name(), Moment::Read, true));
	}
	done.extend(new_list(&target.path));
	made_with(caller, &target, done, Sign::Linked)
}

pub(crate) fn made(caller: &mut Caller<'_>, place: Place) -> io::Result<()> {
	match caller.target(place, false)? {
		Some(target) => made_with(caller, &target, new_list(&target.path), Sign::Made),
		None => Ok(()),
	}
}

pub(crate) fn made_with(
	caller: &mut Caller<'_>,
	target: &Target,
	done: Vec<Action>,
	sign: fn(Vec<u8>) -> Sign,
) -> io::Result<()> {
	let absent = Action::note(target.path.clone(), Moment::Absent, false);
	let folder = Action::note(target.parent(), Moment::Stat, true);
	match target.sight {
		Sight::Missing if has_parent(caller, target)? => {
			caller.tell(Finding::Doubt(Doubt {
				done,
				otherwise: vec![folder, absent],
				sign: sign(target.path.clone()),
			}));
		}
		Sight::Refused => caller.tell(Finding::Done(folder)),
		Sight::Missing | Sight::NotFolder => caller.tell(Finding::Done(absent)),
		Sight::There(_) | Sight::TooLong => looked_at(caller, target, false),
	}
	Ok(())
}

fn has_parent(caller: &Caller<'_>, target: &Target) -> io::Result<bool> {
	let above = sight(&target.parent(), true, caller.thread)?;
	Ok(above.thing().is_some())
}

pub(crate) fn mode_changed(
	caller: &mut Caller<'_>,
	place: Place,
	follow: Follow,
) -> io::Result<()> {
	let follows = follow.is_wanted(&caller.argument_list);
	if let Some(target) = caller.target_or_descriptor(place, follows)? {
		mode_noted(caller, &target, follows);
	}
	Ok(())
}

fn mode_noted(caller: &mut Caller<'_>, target: &Target, follows: bool) {
	if target.usable_thing().is_some() {
		caller.note_target(target, Moment::Mode, follows);
	} else {
		looked_at(caller, target, follows);
	}
}

fn new_list(path: &[u8]) -> Vec<Action> {
	[Moment::Absent, Moment::Write]
		.map(|moment| Action::note(path.to_vec(), moment, false))
		.to_vec()
}

pub(crate) fn removed(caller: &mut Caller<'_>, place: Place) -> io::Result<()> {
	let Some(mut target) = caller.target(place, false)? else {
		return Ok(());
	};
	if let Some(thing) = target.thing() {
		caller.tell(Finding::Doubt(Doubt {
			done: vec![Action::new(ActionKind::Remove, target.path.clone())],
			otherwise: vec![Action::note(target.path.clone(), Moment::Stat, false)],
			sign: Sign::Gone {
				before: thing.identity,
				path: target.path.clone(),
			},
		}));
	} else {
		target.wants_folder = false;
		looked_at(caller, &target, false);
	}
	Ok(())
}

pub(crate) fn renamed(
	caller: &mut Caller<'_>,
	source_place: Place,
	target_place: Place,
	flag: u64,
) -> io::Result<()> {
	let (Some(source), Some(target)) = (
		caller.target(source_place, false)?,
		caller.target(target_place, false)?,
	) else {
		return Ok(());
	};
	let Some(thing) = source.thing() else {
		looked_at(caller, &source, false);
		looked_at(caller, &target, false);
		return Ok(());
	};
	if target.thing().is_none() && !has_parent(caller, &target)? {
		looked_at(caller, &source, false);
		looked_at(caller, &target, false);
		return Ok(());
	}
	let landing = if flag & EXCHANGE != 0 {
		Landing::Exchange
	} else if flag & NO_REPLACE != 0 {
		Landing::Fresh
	} else {
		Landing::Replace
	};
	let otherwise = [&source, &target]
		.into_iter()
		.filter_map(|one| {
			let moment = one.moment_without()?;
			Some(Action::note(one.path.clone(), moment, false))
		})
		.collect();
	caller.tell(Finding::Doubt(Doubt {
		done: vec![
			Action::new(ActionKind::Rename(landing), source.path.clone())
				.with_target(target.path.clone()),
		],
		otherwise,
		sign: Sign::Gone {
			before: thing.identity,
			path: source.path.clone(),
		},
	}));
	Ok(())
}

pub(crate) fn soft_linked(caller: &mut Caller<'_>, place: Place, text: usize) -> io::Result<()> {
	let address = caller.argument(text);
	let Some(word) = caller.memory.text(caller.thread, address)? else {
		return Ok(());
	};
	match caller.target(place, false)? {
		Some(target) => {
			let link = Action::new(ActionKind::Symlink, target.path.clone()).with_target(word);
			made_with(caller, &target, vec![link], Sign::Linked)
		}
		None => Ok(()),
	}
}
