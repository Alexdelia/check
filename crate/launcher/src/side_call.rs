use crate::call::{Call, NONE};
use crate::deed::{Deed, Post};

pub(crate) static SIDE_LIST: [Call; 18] = [
	Call::new("bind", [49, 200, 361], Deed::Bind),
	Call::new("chroot", [161, 51, 61], Deed::NewRoot),
	Call::new("connect", [42, 203, 362], Deed::Connect),
	Call::new("fsmount", [432; 3], Deed::MoveTree),
	Call::new("io_uring_setup", [425; 3], Deed::AsyncRing),
	Call::new("mount", [165, 40, 21], Deed::Mount),
	Call::new("move_mount", [429; 3], Deed::MoveTree),
	Call::new("pivot_root", [155, 41, 217], Deed::MoveTree),
	Call::new("prctl", [157, 167, 172], Deed::ProcessControl),
	Call::new("seccomp", [317, 277, 354], Deed::Filter),
	Call::new(
		"sendmmsg",
		[307, 269, 345],
		Deed::Send(Post::WithHeaderList),
	),
	Call::new("sendmsg", [46, 211, 370], Deed::Send(Post::WithHeader)),
	Call::new("sendto", [44, 206, 369], Deed::Send(Post::ToAddress)),
	Call::new("setns", [308, 268, 346], Deed::MoveTree),
	Call::new("setsid", [112, 157, 66], Deed::NewSession),
	Call::new("socketcall", [NONE, NONE, 102], Deed::SocketCall),
	Call::new("umount", [NONE, NONE, 22], Deed::MoveTree),
	Call::new("umount2", [166, 39, 52], Deed::MoveTree),
];
