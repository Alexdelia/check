use crate::action::{Action, ActionKind};
use crate::answer::Answer;
use crate::byte_path::parent_folder;
use crate::call::{Call, Outcome};
use crate::lookup::{looked, note};
use crate::path_use::Moment;
use crate::syscall::Event;

pub(crate) fn failed_making(call: &Call<'_>, answer: Answer, path: Vec<u8>) -> Vec<Event> {
	match answer {
		Answer::Missing | Answer::NotFolder => note(path, Moment::Absent, call),
		Answer::Present => note(path, Moment::Stat, call),
		Answer::Refused => note(parent_folder(&path), Moment::Stat, call),
		Answer::Silent | Answer::TooLong => Vec::new(),
	}
}

fn failed_move(call: &Call<'_>, answer: Answer, source: Vec<u8>, target: Vec<u8>) -> Vec<Event> {
	let moment = match answer {
		Answer::Missing => Moment::Absent,
		Answer::NotFolder | Answer::Present => Moment::Stat,
		Answer::Refused => return note(source, Moment::Stat, call),
		Answer::Silent | Answer::TooLong => return Vec::new(),
	};
	[source, target]
		.into_iter()
		.flat_map(|path| note(path, moment, call))
		.collect()
}

pub(crate) fn linked(call: &Call<'_>, path_list: Vec<Vec<u8>>) -> Vec<Event> {
	let mut path_iterator = path_list.into_iter();
	let target = path_iterator.next().unwrap_or_default();
	made_with(call, path_iterator.next(), |path| {
		Action::new(ActionKind::Symlink, path).with_target(target)
	})
}

pub(crate) fn made(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	made_with(call, first, |path| Action::note(path, Moment::Write, false))
}

fn made_with<Make>(call: &Call<'_>, first: Option<Vec<u8>>, make: Make) -> Vec<Event>
where
	Make: FnOnce(Vec<u8>) -> Action,
{
	let Some(path) = first else {
		return Vec::new();
	};
	match call.outcome {
		Outcome::Done => vec![Event::Done(make(path))],
		Outcome::Failed(answer) => failed_making(call, answer, path),
		Outcome::Unknown => Vec::new(),
	}
}

pub(crate) fn moved(call: &Call<'_>, path_list: Vec<Vec<u8>>) -> Vec<Event> {
	let mut path_iterator = path_list.into_iter();
	let Some(source) = path_iterator.next() else {
		return Vec::new();
	};
	let Some(target) = path_iterator.next() else {
		return made(call, Some(source));
	};
	match call.outcome {
		Outcome::Done if call.name.starts_with(b"rename") => vec![Event::Done(
			Action::new(ActionKind::Rename, source).with_target(target),
		)],
		Outcome::Done => vec![
			Event::Done(Action::note(source, Moment::Read, true)),
			Event::Done(Action::note(target, Moment::Write, false)),
		],
		Outcome::Failed(answer) => failed_move(call, answer, source, target),
		Outcome::Unknown => Vec::new(),
	}
}

pub(crate) fn removed(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	match first {
		Some(path) if call.is_done() => vec![Event::Done(Action::new(ActionKind::Remove, path))],
		other => looked(call, other),
	}
}

pub(crate) fn truncated(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	match first {
		Some(path) if call.is_done() => note(path, Moment::Write, call),
		other => looked(call, other),
	}
}
