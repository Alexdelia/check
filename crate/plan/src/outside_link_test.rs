use crate::test_support::bench::Bench;

const FILE_LIST: [(&str, &str); 2] = [("a/b.txt", "b"), ("c.txt", "c")];

fn based(setting: &str, link: &str, target: &str) -> Bench {
	let mut bench = Bench::new(setting, &FILE_LIST);
	bench.disk.write("../outside/word", "1");
	bench.disk.write("d/kept", "");
	bench.disk.link(link, target);
	bench.as_base();
	bench
}

#[test]
fn every_way_to_read_a_link_out_of_the_tree_widens() {
	let by_file = "[check.a]\ncommand = [\"x\", \"{file}\"]\nfile = [\"*.txt\"]\n";
	for (setting, link, target) in [
		(
			"[check.a]\ncommand = [\"x\"]\ninput = [\"*.txt\", \"word\"]\n".to_owned(),
			"word",
			"../outside",
		),
		(
			format!("{by_file}input = [\"word\"]\n"),
			"word",
			"../outside/word",
		),
		(
			format!(
				"{named}input = []\n",
				named = by_file.replace("\"x\",", "\"x\", \"--rule\", \"d/\",")
			),
			"d/word",
			"../../outside/word",
		),
	] {
		let bench = based(&setting, link, target);
		assert!(
			bench.outcome()[0].starts_with("a run "),
			"{setting}: {found:?}",
			found = bench.outcome()
		);
		bench.pass();
		assert!(bench.outcome()[0].starts_with("a passed "), "{setting}");
		bench.disk.write("../outside/word", "2");
		assert!(bench.outcome()[0].starts_with("a run "), "{setting}");

		let inside = based(&setting, link, "c.txt");
		assert_eq!(inside.outcome(), ["a skipped Untouched"], "{setting}");
	}
}

#[test]
fn configuration_named_by_its_outside_path_widens() {
	let probe = Bench::new("", &[]);
	probe.disk.write("../shared.toml", "1");
	let shared = probe.disk.root.parent().unwrap().join("shared.toml");
	let setting = format!(
		"[check.typos]\nfile = [\"*.txt\"]\nconfig = \"{shared}\"\n",
		shared = shared.display()
	);
	let mut bench = Bench::new(&setting, &FILE_LIST);
	bench.as_base();

	assert!(bench.outcome()[0].starts_with("typos run a/b.txt run c.txt"));
	bench.pass();
	assert_eq!(bench.outcome(), ["typos passed 2"]);
	probe.disk.write("../shared.toml", "2");
	assert!(bench.outcome()[0].starts_with("typos run a/b.txt run c.txt"));
}
