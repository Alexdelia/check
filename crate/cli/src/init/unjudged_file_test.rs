use crate::test_support::translated_hook::translated_from;

const ORIGIN: &str = "https://github.com/pre-commit/pre-commit-hooks";

#[test]
fn file_a_preset_leaves_out_by_itself_is_told() {
	let file_list = [
		("a.csv", ""),
		("a.snap", ""),
		("a.txt", ""),
		("old/b.csv", ""),
	];
	for (id, wanted) in [
		("trailing-whitespace", "a.csv, a.snap"),
		("end-of-file-fixer", "a.snap"),
	] {
		let hook = format!("  - id: {id}\n    exclude: ^old/\n");
		let found = translated_from(ORIGIN, &hook, &file_list, &[]);
		assert_eq!(
			found.note_list,
			[format!("{id}: its preset leaves out by itself: {wanted}")]
		);
		let without = translated_from(ORIGIN, &hook, &file_list[2..], &[]);
		assert_eq!(without.note_list, [""; 0], "{id}");
	}
}
