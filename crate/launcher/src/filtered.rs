use std::io;

use listener::Listener;
use rustix::thread::set_no_new_privs;

use crate::architecture::{Architecture, machine_list};

pub(crate) fn filtered(is_marked: bool) -> io::Result<Listener> {
	set_no_new_privs(true)?;
	Listener::install(&machine_list(Architecture::here(), is_marked))
}
