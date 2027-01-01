use policy::Policy;

use crate::preset::test_support::Request;
use crate::{Kind, PresetUnit, Subject, preset_list};

#[test]
fn subject_of_every_preset_is_the_one_of_its_kind() {
	for preset in preset_list() {
		let kind = Request::default()
			.with_required(preset)
			.build(preset.name)
			.unwrap();
		let expected = match kind {
			Kind::Command(_) if preset.unit == PresetUnit::Folder => Subject::PresetFolder,
			Kind::Command(_) => Subject::PresetCommand,
			Kind::Format(_) => Subject::PresetFormat,
			Kind::Policy(Policy::CommitMessage(_)) => Subject::Message,
			Kind::Policy(_) => Subject::Policy,
			Kind::Test(_) => Subject::Test,
		};
		assert_eq!(preset.subject, expected, "{name}", name = preset.name);
	}
}
