use std::io;

use listener::Listener;
use rustix::thread::set_no_new_privs;

use crate::architecture::{Architecture, machine_list};
use crate::extent::Extent;

pub(crate) fn filtered(extent: Extent) -> io::Result<Listener> {
	set_no_new_privs(true)?;
	Listener::install(&machine_list(Architecture::here(), extent))
}
