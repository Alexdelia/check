use app::Exit;

pub(crate) fn worse_exit(known: Exit, new: Exit) -> Exit {
	if new == Exit::Ok || (known == Exit::Code(1) && new == Exit::Unavailable) {
		known
	} else {
		new
	}
}
