use crate::guess::excerpt::Excerpt;
use crate::test_support::line_text;

#[test]
fn short_text_is_read_whole() {
	let excerpt = Excerpt::of(vec!["one\ntwo\n"]);
	assert_eq!(
		(excerpt.is_cut, excerpt.part_list),
		(false, vec!["one\ntwo\n"])
	);
}

#[test]
fn long_text_is_read_at_both_ends_in_whole_lines() {
	let text = line_text(4_000, |number| format!("line {number:0995}\n"));
	let excerpt = Excerpt::of(vec![&text]);
	let [head, tail] = excerpt.part_list[..] else {
		panic!("not two parts")
	};
	assert!(excerpt.is_cut);
	assert!(head.starts_with(&format!("line {first:0995}\n", first = 1_i32)));
	assert!(tail.ends_with("4000\n"));
	assert!(
		head.lines()
			.chain(tail.lines())
			.all(|line| line.len() == 1000)
	);
}

#[test]
fn line_without_an_end_is_cut_between_characters() {
	let text = "\u{fc}\u{20ac}".repeat(1 << 19);
	let excerpt = Excerpt::of(vec![&text]);
	assert!(excerpt.is_cut);
	assert!(excerpt.part_list.iter().all(|part| !part.is_empty()));
}
