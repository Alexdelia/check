use std::fmt::Write as _;
use std::fs;

use crate::project::Project;
use crate::started::{Started, wait_until};

const LONG_COUNT: usize = 6;

fn gated(setting: &str, name: &str, shared: &Project) -> Project {
	let mut project = Project::new(setting);
	project.tool(
		"gated",
		&format!(
			"top={top}\necho {name} >>\"$top/order.log\"\necho go >\"$top/started\"\nread -r _ <\"$top/gate\"\n",
			top = shared.path("").display()
		),
	);
	project.set("CHECK_CACHE_DIR", shared.path("cache"));
	project
}

#[test]
fn short_run_waits_for_one_check_of_a_long_run_and_not_for_all() {
	let mut setting = String::new();
	for number in 0..LONG_COUNT {
		write!(
			setting,
			"[check.c{number}]\ncommand = [\"gated\", \"{number}\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n"
		)
		.unwrap();
	}
	let shared = Project::new("");
	drop(shared.fifo("started"));
	drop(shared.fifo("gate"));
	let long = gated(&setting, "long", &shared);
	let short = gated(
		"[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"**\"]\n",
		"short",
		&shared,
	);
	let argument_list = ["run", "full", "--jobs", "1"];
	let first = Started::new(&long, "first", &argument_list);
	drop(fs::read(shared.path("started")).unwrap());
	let second = Started::new(&short, "second", &argument_list);
	wait_until(&|| second.has_open(&shared.path("cache/slot")));
	for _ in 0..LONG_COUNT {
		fs::write(shared.path("gate"), "\n").unwrap();
		drop(fs::read(shared.path("started")).unwrap());
	}
	fs::write(shared.path("gate"), "\n").unwrap();

	assert_eq!(first.end().code, Some(0_i32));
	assert_eq!(second.end().code, Some(0_i32));
	let order = fs::read_to_string(shared.path("order.log")).unwrap();
	let place = order.lines().position(|line| line == "short").unwrap();
	assert!(place <= 2, "{order}");
}
