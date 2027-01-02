use crate::Check;
use crate::test_support::folder_preset::folder_check;

const OWN: &str = "[check.a]\ncommand = [\"a\"]\nmarker = \"app.lock\"\n";
const FILE_LIST: [&str; 7] = [
	"app/app.lock",
	"app/gen/a.py",
	"vendor/app.lock",
	"vendor/b c.py",
	"vendor/lib/a.py",
	"vendor/ours/app.lock",
	"vendor/ours/a.py",
];

fn idle_list(check: &Check) -> Vec<&str> {
	check
		.glob_list
		.iter()
		.filter(|glob| glob.takes_no_folder)
		.map(|glob| glob.pattern.as_str())
		.collect()
}

fn own_check(head: &str, exclude: &str) -> Check {
	let file_list = FILE_LIST.map(|name| (name, ""));
	folder_check(&format!("{head}{OWN}exclude = [{exclude}]\n"), &file_list).unwrap()
}

#[test]
fn entry_that_takes_no_folder_is_known() {
	for (exclude, expected) in [
		("'vendor/'", &[][..]),
		("'vendor/', 'vendor/ours/'", &[]),
		("'vendor/', 'vendor/'", &[]),
		("'ours/'", &[]),
		("{ regex = '^vendor/' }", &[]),
		("'vendor/*', 'vendor/*/**'", &[]),
		("{ regex = '^vendor/[^.]*$' }, { regex = '[.]' }", &[]),
		("'vendor/', '!vendor/lib/'", &[]),
		("'vendor/', '!app.lock'", &["vendor/"]),
		("'app/gen/'", &["app/gen/"]),
		("'vendor/', 'app/gen/'", &["app/gen/"]),
		("'vendor/', 'vendor/b c.py'", &["vendor/b c.py"]),
		("'*.lock', '*.py'", &["*.lock", "*.py"]),
		("'app/app.lock'", &["app/app.lock"]),
		("'vendor/', { regex = '^app/gen/' }", &["^app/gen/"]),
	] {
		assert_eq!(idle_list(&own_check("", exclude)), expected, "{exclude}");
	}
}

#[test]
fn of_2_entries_that_do_the_same_only_1_is_idle() {
	let file_list = [("one/app.lock", ""), ("one/deep/a.py", "")];
	for (exclude, expected) in [
		("'one/*', 'one/*/**', 'one/*/*'", &["one/*/**"][..]),
		("'one/*', 'one/*/*'", &[]),
		(
			"'one/*/**', 'one/*', { regex = '^one/deep/' }",
			&["one/*/**"],
		),
		("'one/*/**', 'one/', 'one/*/**'", &["one/*/**", "one/*/**"]),
	] {
		let check = folder_check(&format!("{OWN}exclude = [{exclude}]\n"), &file_list).unwrap();
		assert_eq!(check.folder_set.len(), 0, "{exclude}");
		assert_eq!(idle_list(&check), expected, "{exclude}");
	}
}

#[test]
fn entry_for_a_folder_inside_of_the_outermost_one_is_idle() {
	let file_list = [
		("one/solve.ini", ""),
		("one/deep/solve.ini", ""),
		("one/deep/a.py", ""),
		("two/solve.ini", ""),
	];
	let setting = "[check.solve]\nexclude = [\"one/deep/\", \"two/\"]\n";
	let check = folder_check(setting, &file_list).unwrap();
	assert_eq!(idle_list(&check), ["one/deep/"]);
	let every = "[check.solve]\nexclude = [\"one/\", \"two/\"]\n";
	assert_eq!(
		idle_list(&folder_check(every, &file_list).unwrap()),
		[""; 0]
	);
	let fixed = folder_check(&format!("{setting}directory = \"one\"\n"), &file_list).unwrap();
	assert_eq!(idle_list(&fixed), ["one/deep/", "two/"]);
}

#[test]
fn entry_that_keeps_a_name_from_the_command_works() {
	let file_list = [("one/lock.toml", ""), ("one/a.py", "")];
	let setting = "[check.lock]\nexclude = [\"one/a.py\"]\n";
	assert_eq!(
		idle_list(&folder_check(setting, &file_list).unwrap()),
		[""; 0]
	);
	let whole = format!("{setting}target = [\".\"]\n");
	assert_eq!(
		idle_list(&folder_check(&whole, &file_list).unwrap()),
		["one/a.py"]
	);
}
