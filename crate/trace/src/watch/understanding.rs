use std::fs;
use std::io;

use launcher::{Call, Deed, Follow, Place};

use crate::watch::caller::Caller;
use crate::watch::change_deed::{
	descriptor_mode_changed, emptied, hard_linked, made, mode_changed, removed, renamed,
	soft_linked,
};
use crate::watch::changed::Changed;
use crate::watch::filter_deed::{filtered, filtered_by_prctl};
use crate::watch::finding::Finding;
use crate::watch::look_deed::{entered, executed, listed, looked};
use crate::watch::open_deed::opened;
use crate::watch::side_deed::{bound, connected, sent, socket_called};
use crate::watch::thread_status::{has_capability, process_of};

const BIND_MOUNT: u64 = 0x1000;
const CHROOT: u32 = 18;
const CLONE_TREE: u64 = 1;
const FLAG_OF_MOUNT: usize = 3;
const FLAG_OF_RENAME: usize = 4;
const MOUNT: u32 = 21;
const ONLY_PROPAGATES: u64 = 0x001e_0000;
const OTHER_NAMESPACE: &str = "setns";
const READ_ANY_FILE: u32 = 2;
const WITH_FLAG: &str = "renameat2";

pub(crate) fn understood(caller: &mut Caller<'_>, call: &'static Call) -> io::Result<()> {
	if caller.is_blind {
		return understood_without_a_path(caller, call);
	}
	match call.deed() {
		Deed::AsyncRing => asked_for_a_ring(caller),
		Deed::Bind => bound(caller)?,
		Deed::ByHandle => other_view(caller, READ_ANY_FILE, call),
		Deed::ChangeMode(place, follow) => mode_changed(caller, place, follow)?,
		Deed::ChangeModeOfDescriptor => descriptor_mode_changed(caller)?,
		Deed::CloneTree(place) => cloned(caller, place, call)?,
		Deed::Connect => connected(caller)?,
		Deed::Empty(place) => emptied(caller, place)?,
		Deed::Enter(place) => entered(caller, place)?,
		Deed::Execute(place, follow) => executed(caller, place, follow)?,
		Deed::Filter => filtered(caller)?,
		Deed::HardLink(source, target) => hard_linked(caller, source, target)?,
		Deed::List => listed(caller)?,
		Deed::Look(place, follow) => looked(caller, place, follow)?,
		Deed::Make(place) => made(caller, place)?,
		Deed::Mount => mounted(caller, call),
		Deed::MoveTree if call.name() == OTHER_NAMESPACE => {
			caller.tell(Finding::OtherView(call.name()));
		}
		Deed::MoveTree => other_view(caller, MOUNT, call),
		Deed::NewRoot => other_view(caller, CHROOT, call),
		Deed::NewSession => in_new_session(caller),
		Deed::Open(place, flag) => opened(caller, place, flag)?,
		Deed::Remove(place) => removed(caller, place)?,
		Deed::Rename(source, target) => {
			let flag = if call.name() == WITH_FLAG {
				caller.argument(FLAG_OF_RENAME)
			} else {
				0
			};
			renamed(caller, source, target, flag)?;
		}
		Deed::Send(post) => sent(caller, post)?,
		Deed::Signal(_) | Deed::WriteError => {}
		Deed::SocketCall => socket_called(caller)?,
		Deed::ProcessControl => filtered_by_prctl(caller)?,
		Deed::SymbolicLink(place, text) => soft_linked(caller, place, text)?,
	}
	Ok(())
}

fn asked_for_a_ring(caller: &mut Caller<'_>) {
	let program = fs::read_link(format!("/proc/{thread}/exe", thread = caller.thread));
	caller.tell(Finding::Changed(Changed::AsyncRing(
		program.unwrap_or_default(),
	)));
}

fn cloned(caller: &mut Caller<'_>, place: Place, call: &'static Call) -> io::Result<()> {
	if caller.argument(2) & CLONE_TREE != 0 {
		other_view(caller, MOUNT, call);
	}
	looked(caller, place, Follow::Always)
}

fn mounted(caller: &mut Caller<'_>, call: &'static Call) {
	let flag = caller.argument(FLAG_OF_MOUNT);
	if flag & ONLY_PROPAGATES == 0 || flag & BIND_MOUNT != 0 {
		other_view(caller, MOUNT, call);
	}
}

fn other_view(caller: &mut Caller<'_>, capability: u32, call: &'static Call) {
	if has_capability(caller.thread, capability) {
		caller.tell(Finding::OtherView(call.name()));
	}
}

fn in_new_session(caller: &mut Caller<'_>) {
	caller.tell(Finding::NewSession(process_of(caller.thread)));
}

fn understood_without_a_path(caller: &mut Caller<'_>, call: &'static Call) -> io::Result<()> {
	let deed = call.deed();
	if deed == Deed::AsyncRing {
		asked_for_a_ring(caller);
	}
	if matches!(deed, Deed::Execute(_, _)) {
		caller.tell(Finding::Changed(Changed::AnyPrivilege));
	}
	if deed == Deed::NewSession {
		in_new_session(caller);
	}
	if deed == Deed::Filter {
		filtered(caller)?;
	}
	if deed == Deed::ProcessControl {
		filtered_by_prctl(caller)?;
	}
	Ok(())
}
