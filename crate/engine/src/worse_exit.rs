use app::Exit;

const EXIT_ORDER: [Exit; 8] = [
	Exit::Usage,
	Exit::Config,
	Exit::CantCreate,
	Exit::IoError,
	Exit::Code(1),
	Exit::Unavailable,
	Exit::OsError,
	Exit::TempFail,
];

fn rank(exit: Exit) -> usize {
	if exit == Exit::Ok {
		return usize::MAX;
	}
	if exit.code() > Exit::signaled(0).code() {
		return 0;
	}
	EXIT_ORDER
		.iter()
		.position(|known| known.code() == exit.code())
		.unwrap_or(EXIT_ORDER.len())
		.saturating_add(1)
}

pub(crate) fn worse_exit(known: Exit, new: Exit) -> Exit {
	if rank(new) < rank(known) { new } else { known }
}
