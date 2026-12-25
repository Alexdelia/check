use crate::ref_name::RefName;

#[test]
fn part_of_a_push_is_named_by_its_ref() {
	for (ref_name, label, log, whole) in [
		(None, "word", "word.log", None),
		(Some("bad1"), "word:bad1", "word.bad1.log", None),
		(
			Some("feat/Login"),
			"word:feat-login",
			"word.feat+Login.log",
			Some("pushed as feat/Login"),
		),
	] {
		let part = RefName(ref_name);
		assert_eq!(part.label("word").as_str(), label);
		assert_eq!(part.log("word"), log);
		assert_eq!(part.whole().as_deref(), whole);
	}
	assert_eq!(RefName(Some("bad1")).named("odd"), "bad1: odd");
	assert_eq!(RefName::default().named("odd"), "odd");
}
