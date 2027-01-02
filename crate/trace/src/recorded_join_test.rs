use crate::Access;
use crate::test_support::Sandbox;

#[test]
fn record_of_two_processes_holds_what_both_saw() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.write("b", "1");
	sandbox.folder("folder");
	sandbox.link("folder", "link");
	let first = sandbox.record(&[("a", Access::Stat), ("link", Access::Stat)]);
	let second = sandbox.record(&[
		("a", Access::Read),
		("b", Access::Read),
		("link/in", Access::Absent),
	]);
	let whole = first.joined(second).unwrap();
	assert_eq!(sandbox.difference(&whole), None);
	sandbox.write("b", "2");
	assert_eq!(sandbox.difference(&whole).as_deref(), Some("b"));
}

#[test]
fn file_that_changed_between_two_processes_has_no_record() {
	for (before, after) in [(Access::Read, Access::Read), (Access::Absent, Access::Read)] {
		let sandbox = Sandbox::new();
		if before == Access::Read {
			sandbox.write("a", "1");
		}
		let first = sandbox.record(&[("a", before)]);
		sandbox.write("a", "2");
		let second = sandbox.record(&[("a", after)]);
		assert_eq!(first.joined(second), None, "{before:?}");
	}
}
