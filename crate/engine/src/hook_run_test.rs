use app::Exit;
use hook::HookEvent;
use workspace::SettingRequest;

use crate::HookRequest;
use crate::test_support::fake_project::FakeProject;

#[test]
fn hook_outside_a_repository_says_so() {
	let shown = FakeProject::new().hook(&HookRequest {
		argument_list: Vec::new(),
		event: HookEvent::PreCommit,
		setting: SettingRequest::default(),
		stdin: Vec::new(),
	});

	assert_eq!(shown.exit, Exit::Unavailable, "{shown:?}");
	assert_eq!(shown.out, "");
}
