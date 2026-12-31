use crate::unit_flow::UnitFlow;

#[test]
fn first_refusal_stands_until_the_run_ends() {
	let flow = UnitFlow::new();
	assert_eq!(flow.refusal(), None);
	flow.refuse("packages of .venv changed".to_owned());
	flow.refuse("another cause".to_owned());
	assert_eq!(flow.refusal().as_deref(), Some("packages of .venv changed"));
}
