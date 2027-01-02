use crate::watch::kernel_release::is_without_loss;

#[test]
fn kernel_that_can_lose_an_answered_call_is_known_by_its_release() {
	for (release, expected) in [
		("6.18.71\n", true),
		("6.18-rc1", true),
		("7.0.3-arch1", true),
		("6.17.9", false),
		("6.8.0-51-generic", false),
		("5.19.0", false),
		("unknown", false),
		("", false),
	] {
		assert_eq!(is_without_loss(release), expected, "{release}");
	}
}
