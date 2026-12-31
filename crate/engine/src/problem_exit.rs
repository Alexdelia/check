use app::Exit;
use workspace::OpenErrorKind;

#[must_use]
pub const fn problem_exit(kind: OpenErrorKind) -> Exit {
	match kind {
		OpenErrorKind::Missing | OpenErrorKind::Setting => Exit::Config,
		OpenErrorKind::Program => Exit::Unavailable,
		OpenErrorKind::Shell => Exit::Code(1),
		OpenErrorKind::System => Exit::OsError,
		OpenErrorKind::Usage => Exit::Usage,
	}
}
