use app::Exit;
use hook::HookEvent;

use crate::HookRequest;
use crate::hook_run::worse;
use crate::test_support::fake_project::FakeProject;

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
		assert_eq!(worse(known, new), worst, "{known:?} {new:?}");
	}
}

#[test]
fn hook_outside_a_repository_says_so() {
	let shown = FakeProject::new().hook(&HookRequest {
		argument_list: Vec::new(),
		event: HookEvent::PreCommit,
		stdin: Vec::new(),
	});

	assert_eq!(shown.exit, Exit::Unavailable, "{shown:?}");
	assert_eq!(shown.out, "");
}
