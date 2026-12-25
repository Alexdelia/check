use std::io;

use crate::action::{Action, ActionKind};
use crate::answer::Answer;
use crate::call::{Call, Outcome};
use crate::call_path::path_list;
use crate::change::{linked, made, mode_changed, moved, removed, truncated};
use crate::lookup::{entered, executed, link_read, listed, looked, note, opened};
use crate::path_use::Moment;
use crate::socket::Address;
use crate::trace_text::unusable;
use crate::unseen::Unseen;

const PROPAGATION_LIST: [&[u8]; 4] = [b"MS_PRIVATE", b"MS_SHARED", b"MS_SLAVE", b"MS_UNBINDABLE"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Event {
	Born { child: u32, shares_folder: bool },
	Done(Action),
	Enter(Vec<u8>),
	NamedSocket { is_own: bool, name: Vec<u8> },
	Unseen(Unseen),
}

fn born(call: &Call<'_>) -> io::Result<Vec<Event>> {
	if call.number == 0 {
		return Ok(Vec::new());
	}
	if call.mentions(b"CLONE_UNTRACED") {
		return Err(unusable("a process left the tracer with", call.name));
	}
	Ok(vec![Event::Born {
		child: call.number,
		shares_folder: call.mentions(b"CLONE_FS"),
	}])
}

fn changes_what_paths_mean(call: &Call<'_>) -> bool {
	let only_propagates =
		!call.mentions(b"MS_BIND") && PROPAGATION_LIST.iter().any(|flag| call.mentions(flag));
	call.is_done() && !only_propagates
}

fn connected(call: &Call<'_>) -> Vec<Event> {
	let is_missing = call.outcome == Outcome::Failed(Answer::Missing);
	match Address::of(call) {
		Some(Address::Abstract(name)) => vec![Event::NamedSocket {
			is_own: false,
			name,
		}],
		Some(Address::File(path)) if is_missing => note(path, Moment::Absent, call),
		Some(Address::File(path)) => {
			vec![Event::Done(Action::new(ActionKind::Connect, path))]
		}
		Some(Address::Internet(address)) => vec![Event::Unseen(Unseen::Network(address))],
		Some(Address::Local) | None => Vec::new(),
	}
}

pub(crate) fn event_list(call: &Call<'_>) -> io::Result<Vec<Event>> {
	if matches!(call.name, b"sendmmsg" | b"sendmsg" | b"sendto") {
		return Ok(connected(call));
	}
	let path_list = path_list(call)?;
	let first = path_list.first().cloned();
	Ok(match call.name {
		b"creat" | b"open" | b"openat" | b"openat2" => opened(call, first),
		b"execve" | b"execveat" => executed(call, first),
		b"access" | b"faccessat" | b"faccessat2" | b"fstatat64" | b"lstat" | b"lstat64"
		| b"newfstatat" | b"stat" | b"stat64" | b"statx" => looked(call, first),
		b"chown" | b"chown32" | b"fchownat" | b"futimesat" | b"getxattr" | b"lchown"
		| b"lchown32" | b"lgetxattr" | b"listxattr" | b"llistxattr" | b"lremovexattr"
		| b"lsetxattr" | b"name_to_handle_at" | b"open_tree" | b"removexattr" | b"setxattr"
		| b"statfs" | b"statfs64" | b"utime" | b"utimensat" | b"utimensat_time64" | b"utimes" => {
			looked(call, first)
		}
		b"readlink" | b"readlinkat" => link_read(call, first),
		b"chmod" | b"fchmod" | b"fchmodat" | b"fchmodat2" => mode_changed(call, first),
		b"truncate" | b"truncate64" => truncated(call, first),
		b"chdir" | b"fchdir" => entered(call, first),
		b"getdents" | b"getdents64" => listed(call),
		b"clone" | b"clone3" | b"fork" | b"vfork" => born(call)?,
		b"link" | b"linkat" | b"rename" | b"renameat" | b"renameat2" => moved(call, path_list),
		b"symlink" | b"symlinkat" => linked(call, path_list),
		b"mkdir" | b"mkdirat" | b"mknod" | b"mknodat" => made(call, first),
		b"rmdir" | b"unlink" | b"unlinkat" => removed(call, first),
		b"bind" if call.is_done() => named(call),
		b"connect" => connected(call),
		b"io_uring_setup" if call.is_done() => vec![Event::Unseen(Unseen::AsyncRing)],
		b"chroot" | b"mount" | b"move_mount" | b"pivot_root" | b"setns" | b"umount2"
			if changes_what_paths_mean(call) =>
		{
			return Err(unusable(
				"the program changed what a path means with",
				call.name,
			));
		}
		_ => Vec::new(),
	})
}

fn named(call: &Call<'_>) -> Vec<Event> {
	match Address::of(call) {
		Some(Address::Abstract(name)) => vec![Event::NamedSocket { is_own: true, name }],
		Some(Address::File(path)) => vec![Event::Done(Action::new(ActionKind::Bind, path))],
		Some(Address::Internet(_) | Address::Local) | None => Vec::new(),
	}
}
