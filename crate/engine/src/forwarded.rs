use app::Exit;
use capture::Captured;
use ui::Stdio;

pub(crate) fn forwarded(stdio: &mut Stdio, captured: &Captured) -> Exit {
	let mut machine = stdio.machine();
	let error_text = String::from_utf8_lossy(&captured.stderr);
	let text = String::from_utf8_lossy(&captured.stdout);
	let told = machine.err(&error_text).and_then(|()| machine.out(&text));
	match (told, captured.code) {
		(Ok(()), Some(code)) => Exit::child(code),
		(Ok(()), None) => Exit::OsError,
		(Err(_), _) => Exit::IoError,
	}
}
