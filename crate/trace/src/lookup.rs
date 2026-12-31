use rustix::fs::OFlags;

use crate::action::{Action, ActionKind};
use crate::answer::Answer;
use crate::call::{Call, Outcome};
use crate::call_path::descriptor_path;
use crate::change::failed_making;
use crate::named_flag::opening_flag;
use crate::never_input::is_never_input;
use crate::opening::moment_list;
use crate::path_use::Moment;
use crate::syscall::Event;

const LOOK_AT_LINK_LIST: [&[u8]; 21] = [
	b"lchown",
	b"lchown32",
	b"lgetxattr",
	b"llistxattr",
	b"lremovexattr",
	b"lsetxattr",
	b"lstat",
	b"lstat64",
	b"mkdir",
	b"mkdirat",
	b"mknod",
	b"mknodat",
	b"readlink",
	b"readlinkat",
	b"rename",
	b"renameat",
	b"renameat2",
	b"rmdir",
	b"symlink",
	b"unlink",
	b"unlinkat",
];

const NOT_FOLLOWED: &[u8] = b"NOFOLLOW";
const ONLY_NEW: OFlags = OFlags::CREATE.union(OFlags::EXCL);

pub(crate) fn entered(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	let Some(path) = first.or_else(|| descriptor_path(call)) else {
		return Vec::new();
	};
	let enter = call.is_done().then(|| Event::Enter(path.clone()));
	looked(call, Some(path)).into_iter().chain(enter).collect()
}

pub(crate) fn executed(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	let Some(path) = first.or_else(|| descriptor_path(call)) else {
		return Vec::new();
	};
	let Outcome::Failed(answer) = call.outcome else {
		return note(path, Moment::Read, call);
	};
	match answer {
		Answer::Missing | Answer::NotFolder => note(path, Moment::Absent, call),
		Answer::Present | Answer::Refused => note(path, Moment::Read, call),
		Answer::Invalid | Answer::Silent | Answer::TooLong => Vec::new(),
	}
}

fn failed_look(call: &Call<'_>, answer: Answer, path: Vec<u8>) -> Vec<Event> {
	let wants_folder = path.ends_with(b"/")
		|| opening_flag(call).contains(OFlags::DIRECTORY)
		|| matches!(call.name, b"chdir" | b"rmdir");
	match answer {
		Answer::Missing => note(path, Moment::Absent, call),
		Answer::NotFolder if !wants_folder => note(path, Moment::Absent, call),
		Answer::NotFolder | Answer::Present | Answer::Refused => note(path, Moment::Stat, call),
		Answer::Invalid | Answer::Silent | Answer::TooLong => Vec::new(),
	}
}

pub(crate) fn link_read(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	match first {
		Some(path) if call.outcome == Outcome::Failed(Answer::Invalid) => {
			note(path, Moment::Stat, call)
		}
		other => looked(call, other),
	}
}

pub(crate) fn listed(call: &Call<'_>) -> Vec<Event> {
	descriptor_path(call)
		.filter(|_| call.is_done())
		.map_or_else(Vec::new, |path| note(path, Moment::List, call))
}

pub(crate) fn looked(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	let Some(path) = first else {
		return Vec::new();
	};
	match call.outcome {
		Outcome::Done => note(path, Moment::Stat, call),
		Outcome::Failed(answer) => failed_look(call, answer, path),
		Outcome::Unknown => Vec::new(),
	}
}

pub(crate) fn note(path: Vec<u8>, moment: Moment, call: &Call<'_>) -> Vec<Event> {
	if is_never_input(&path) {
		return Vec::new();
	}
	let follows = !LOOK_AT_LINK_LIST.contains(&call.name)
		&& !call.mentions(NOT_FOLLOWED)
		&& !opening_flag(call).contains(ONLY_NEW);
	vec![Event::Done(Action::note(path, moment, follows))]
}

pub(crate) fn opened(call: &Call<'_>, first: Option<Vec<u8>>) -> Vec<Event> {
	let Some(path) = first else {
		return Vec::new();
	};
	match call.outcome {
		Outcome::Done => opened_as(call, &path),
		Outcome::Failed(answer) if opening_flag(call).contains(OFlags::CREATE) => {
			failed_making(call, answer, path)
		}
		Outcome::Failed(answer) => failed_look(call, answer, path),
		Outcome::Unknown => Vec::new(),
	}
}

fn opened_as(call: &Call<'_>, path: &[u8]) -> Vec<Event> {
	let real = Some(call.real_path.as_ref()).filter(|real| !real.is_empty() && *real != path);
	let alias = real.map(|name| {
		Event::Done(Action::new(ActionKind::OpenAs, path.to_vec()).with_target(name.to_vec()))
	});
	let moment_list = moment_list(opening_flag(call));
	[Some(path), real]
		.into_iter()
		.flatten()
		.flat_map(|name| {
			moment_list
				.iter()
				.flat_map(|moment| note(name.to_vec(), *moment, call))
		})
		.chain(alias)
		.collect()
}
