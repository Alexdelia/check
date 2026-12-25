use app::Exit;

use crate::worse_exit::worse_exit;

#[test]
fn worst_exit_of_2_refs_is_kept() {
	for (known, new, worst) in [
		(Exit::Ok, Exit::Ok, Exit::Ok),
		(Exit::Code(1), Exit::Ok, Exit::Code(1)),
		(Exit::Ok, Exit::Unavailable, Exit::Unavailable),
		(Exit::Unavailable, Exit::Code(1), Exit::Code(1)),
		(Exit::Code(1), Exit::Unavailable, Exit::Code(1)),
		(Exit::Code(1), Exit::Config, Exit::Config),
	] {
		assert_eq!(worse_exit(known, new), worst, "{known:?} {new:?}");
	}
}
