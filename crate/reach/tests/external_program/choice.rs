use crate::compiled::{Workshop, changed, reach, set};

const SOURCE: &str = r#"
use std::hint::black_box;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

static FIRST: AtomicU32 = AtomicU32::new(0);
static SECOND: AtomicU32 = AtomicU32::new(0);
static LIMIT: u32 = 7;
static TABLE: [fn(u32) -> u32; 2] = [double, triple];

trait Shape { fn area(&self) -> u32; }
struct Square(u32);
impl Shape for Square { #[inline(never)] fn area(&self) -> u32 { black_box(self.0) * 5 } }

struct Guard<'g>(&'g std::cell::Cell<u32>);
impl Drop for Guard<'_> { #[inline(never)] fn drop(&mut self) { self.0.set(black_box(61)); } }

#[inline(never)] fn count() -> u32 { FIRST.fetch_add(1, Relaxed); SECOND.load(Relaxed) }
#[inline(never)] fn double(n: u32) -> u32 { black_box(n) * 2 }
#[inline(never)] fn triple(n: u32) -> u32 { black_box(n) * 3 }
#[inline(always)] fn inlined(n: u32) -> u32 { black_box(n) + 11 }
#[inline(never)] fn even(n: u32) -> bool { if black_box(n) == 0 { true } else { odd(n - 1) } }
#[inline(never)] fn odd(n: u32) -> bool { if black_box(n) == 0 { false } else { even(n - 1) } }
#[inline(never)] fn told() -> &'static str { black_box("first words") }
#[inline(never)] fn width<T>() -> usize { black_box(std::mem::size_of::<T>()) }
#[inline(never)] fn refused(n: u32) { if black_box(n) == 3 { panic!("not a three") } }

#[test] fn counts() { assert_eq!(count(), 0); }
#[test] fn drops() { let c = std::cell::Cell::new(0); drop(Guard(&c)); assert_eq!(c.get(), 61); }
#[test] fn inlines() { assert_eq!(inlined(1), 12); }
#[test] fn measures() { assert_eq!(width::<u32>(), 4); }
#[test] fn reads_static() { assert_eq!(*black_box(&LIMIT), 7); }
#[test] fn refuses() { refused(2); }
#[test] fn rings() { assert!(even(4)); }
#[test] fn shapes() { let s: &dyn Shape = black_box(&Square(2)); assert_eq!(s.area(), 10); }
#[test] fn stands_alone() { assert_eq!(black_box(1), 1); }
#[test] fn tells() { assert_eq!(told(), "first words"); }
#[test] fn walks_table() { for f in black_box(&TABLE) { assert!(f(2) > 0); } }
"#;

const CODE_EDIT_LIST: [Edit; 5] = [
	("+ 11", "+ 12", "inlines"),
	("* 5", "* 6", "shapes"),
	("{ false }", "{ true }", "rings"),
	("black_box(61)", "black_box(62)", "drops"),
	("not a three", "not a tree!", "refuses"),
];
const DATA_EDIT_LIST: [Edit; 5] = [
	("LIMIT: u32 = 7", "LIMIT: u32 = 8", "reads_static"),
	("\"first words\") }", "\"other words\") }", "tells"),
	("* 3 }", "* 4 }", "walks_table"),
	("SECOND.load", "FIRST.load", "counts"),
	("width::<u32>(), 4", "width::<u64>(), 4", "measures"),
];

type Edit = (&'static str, &'static str, &'static str);

fn choose(edit_list: &[Edit], option_list: &[&str]) {
	let workshop = Workshop::new();
	let mut source = SOURCE.to_owned();
	for (from, to, _) in edit_list {
		assert!(source.contains(from), "{from}");
		source = source.replacen(from, to, 1);
	}
	let before = reach(&[&workshop.tests(SOURCE, option_list)]);
	let after = reach(&[&workshop.tests(&source, option_list)]);
	let expected: Vec<_> = edit_list.iter().map(|(_, _, name)| *name).collect();

	assert_eq!(before.test_map.len(), 11);
	assert_eq!(changed(&before, &after), set(&expected), "{option_list:?}");
	assert_ne!(before.whole, after.whole);
	assert_eq!(before.main, after.main);
	assert_eq!(before.root, after.root);
}

fn choose_both(option_list: &[&str]) {
	choose(&CODE_EDIT_LIST, option_list);
	choose(&DATA_EDIT_LIST, option_list);
}

#[test]
fn each_edit_chooses_its_test() {
	choose_both(&["-Csymbol-mangling-version=v0"]);
}

#[test]
fn each_edit_chooses_its_test_with_old_names() {
	choose_both(&["-Csymbol-mangling-version=legacy", "-Zunstable-options"]);
}

#[test]
fn each_edit_chooses_its_test_in_optimised_code() {
	choose_both(&["-Copt-level=1"]);
}

#[test]
fn each_edit_chooses_its_test_in_fast_code_with_debug_information() {
	choose_both(&["-Copt-level=3", "-Cdebuginfo=2"]);
}

#[test]
fn exchanged_rows_of_a_table_choose_its_walker() {
	choose(
		&[("[double, triple]", "[triple, double]", "walks_table")],
		&[],
	);
}
