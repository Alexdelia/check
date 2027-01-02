use std::io;
use std::net::SocketAddr;

use launcher::Post;

use crate::action::{Action, ActionKind};
use crate::path_use::Moment;
use crate::socket_key::SocketKey;
use crate::unseen::Unseen;
use crate::watch::address::Address;
use crate::watch::caller::{Caller, number};
use crate::watch::caller_socket::{protocol_behind, socket_behind, socket_link};
use crate::watch::doubt::{Doubt, Sign};
use crate::watch::finding::Finding;
use crate::watch::handed_over::handed_over;
use crate::watch::listening::{Behind, Door, is_in_own_network};
use crate::watch::look_deed::looked_at;
use crate::watch::protocol::Protocol;
use crate::watch::sight::Sight;

const LONGEST_ADDRESS: u64 = 128;
const LONGEST_MESSAGE_LIST: u64 = 1024;
const SOCKET_BIND: u64 = 2;
const SOCKET_CONNECT: u64 = 3;
const SOCKET_SEND_MESSAGE: u64 = 16;
const SOCKET_SEND_MESSAGE_LIST: u64 = 20;
const SOCKET_SEND_TO: u64 = 11;

pub(crate) fn bound(caller: &mut Caller<'_>) -> io::Result<()> {
	match address(caller, caller.argument(1), caller.argument(2))? {
		Address::Abstract(_) | Address::Internet(_) => claimed(caller),
		Address::File(text) => {
			if let Some(target) = caller.target_named(&text)?
				&& target.sight == Sight::Missing
			{
				caller.tell(Finding::Doubt(Doubt {
					done: vec![Action::new(ActionKind::Bind, target.path.clone())],
					otherwise: vec![Action::note(target.path.clone(), Moment::Absent, true)],
					sign: Sign::Bound(target.path),
				}));
			}
		}
		Address::Local | Address::Other(_) => {}
	}
	Ok(())
}

pub(crate) fn called(caller: &mut Caller<'_>, at: u64, length: u64) -> io::Result<()> {
	match address(caller, at, length)? {
		Address::Abstract(name) => knocked(caller, &Door::Abstract(name)),
		Address::File(text) => {
			if let Some(target) = caller.target_named(&text)? {
				if let Some(thing) = target.thing() {
					let socket = SocketKey::of_file(&thing.stamp);
					caller.tell(Finding::Done(Action::visit(target.path, socket)));
				} else if target.sight == Sight::Refused {
					caller.tell(Finding::Done(Action::new(ActionKind::Connect, target.path)));
				} else {
					looked_at(caller, &target, true);
				}
			}
		}
		Address::Internet(address) => knocked_at_port(caller, address),
		Address::Local => {}
		Address::Other(family) => caller.tell(Finding::Unseen(Unseen::Network(format!(
			"address family {family}"
		)))),
	}
	Ok(())
}

pub(crate) fn connected(caller: &mut Caller<'_>) -> io::Result<()> {
	called(caller, caller.argument(1), caller.argument(2))
}

pub(crate) fn sent(caller: &mut Caller<'_>, post: Post) -> io::Result<()> {
	let first = caller.argument(1);
	match post {
		Post::ToAddress => called(caller, caller.argument(4), caller.argument(5)),
		Post::WithHeader => with_header(caller, first),
		Post::WithHeaderList => {
			let step: u64 = if caller.is_short { 32 } else { 64 };
			let count = caller.argument(2).min(LONGEST_MESSAGE_LIST);
			(0..count).try_for_each(|at| {
				with_header(caller, first.saturating_add(step.saturating_mul(at)))
			})
		}
	}
}

pub(crate) fn socket_called(caller: &mut Caller<'_>) -> io::Result<()> {
	let call = caller.argument(0);
	let text = caller.byte_list(caller.argument(1), 24)?;
	let word_list = text.chunks(4).map(number);
	for (argument, word) in caller.argument_list.iter_mut().zip(word_list) {
		*argument = word;
	}
	match call {
		SOCKET_BIND => bound(caller),
		SOCKET_CONNECT => connected(caller),
		SOCKET_SEND_MESSAGE => sent(caller, Post::WithHeader),
		SOCKET_SEND_MESSAGE_LIST => sent(caller, Post::WithHeaderList),
		SOCKET_SEND_TO => sent(caller, Post::ToAddress),
		_ => Ok(()),
	}
}

fn address(caller: &mut Caller<'_>, at: u64, length: u64) -> io::Result<Address> {
	let size = usize::try_from(length.min(LONGEST_ADDRESS)).unwrap_or_default();
	if at == 0 || size == 0 {
		return Ok(Address::Local);
	}
	caller.byte_list(at, size).map(|found| Address::of(&found))
}

fn claimed(caller: &mut Caller<'_>) {
	let socket = socket_behind(&socket_link(caller.thread, caller.argument(0)));
	if let Some(number) = socket.filter(|known| !caller.handed_in.contains(known)) {
		caller.tell(Finding::Done(Action::own(SocketKey::of_number(number))));
	}
}

fn knocked(caller: &mut Caller<'_>, door: &Door) {
	let behind = if is_in_own_network(caller.thread) {
		door.behind()
	} else {
		Behind::Unknown
	};
	for action in door.action_list(&behind) {
		caller.tell(Finding::Done(action));
	}
	let otherwise = match behind {
		Behind::Nobody => vec![Action::new(ActionKind::Refuse, door.name())],
		Behind::Somebody(_) => Vec::new(),
		Behind::Unknown => return,
	};
	caller.tell(Finding::Doubt(Doubt {
		done: Vec::new(),
		otherwise,
		sign: Sign::Opened(door.clone()),
	}));
}

fn knocked_at_port(caller: &mut Caller<'_>, address: SocketAddr) {
	let link = socket_link(caller.thread, caller.argument(0));
	match protocol_behind(&link) {
		Some(protocol) => {
			if protocol == Protocol::Datagram {
				claimed(caller);
			}
			knocked(caller, &Door::Internet(address, protocol));
		}
		None => caller.tell(Finding::Done(Action::new(
			ActionKind::Reach,
			address.to_string().into_bytes(),
		))),
	}
}

fn with_header(caller: &mut Caller<'_>, at: u64) -> io::Result<()> {
	let step = if caller.is_short { 4 } else { 8 };
	let name = caller.word(at)?;
	let length = caller.word(at.saturating_add(step))? & u64::from(u32::MAX);
	called(caller, name, length)?;
	if caller.part_view.is_none() {
		return Ok(());
	}
	let control = caller.word(at.saturating_add(step.saturating_mul(4)))?;
	let size = caller.word(at.saturating_add(step.saturating_mul(5)))?;
	handed_over(caller, control, size)
}
