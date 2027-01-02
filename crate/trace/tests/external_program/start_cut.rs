use std::fs;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use trace::{Access, Cut, Part, Report, StartRule, TestCall};

use crate::part_sum::assert_sum;
use crate::project::Project;

const GONE_AT_ONCE: &str =
	"echo \"$1\" >name; (read -r path <name; rm name; read -r line <\"$path\"); read -r line <a";
const STARTS_2: &str = "bash -c 'read -r line <b; cat b; :' & bash -c 'read -r line <c; (cat c; :); :' & wait; read -r line <a";

#[derive(Debug)]
struct Heard {
	parent: u32,
	process: u32,
	word_list: Vec<String>,
}

fn divided(project: &Project, rule: StartRule, script: &str) -> Report {
	let cut = Cut {
		document_folder: None,
		start_rule: Some(rule),
	};
	let (captured, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", script],
	);
	assert!(captured.passed(), "{captured:?}");
	assert_sum(
		&project.watched_trace(),
		&report.part_list,
		&project.path("home"),
	);
	report
}

fn project() -> Project {
	let project = Project::with_supervisor();
	for name in ["a", "b", "c"] {
		project.write(name, "a\n");
	}
	project
}

fn read_list(project: &Project, part: &Part) -> Vec<&'static str> {
	["a", "b", "c"]
		.into_iter()
		.filter(|name| part.access(&project.path(name)) == Some(Access::Read))
		.collect()
}

#[test]
fn started_program_and_its_children_are_1_part() {
	let project = project();
	let rule: StartRule = Arc::new(|start| {
		start
			.argument_list
			.get(2)
			.is_some_and(|word| word.to_string_lossy().starts_with("read -r line <c"))
	});
	let part_list = divided(&project, rule, STARTS_2).part_list;
	let [above, below] = part_list.as_slice() else {
		panic!("{part_list:?}")
	};
	assert_eq!(read_list(&project, above), ["a", "b"]);
	assert_eq!(read_list(&project, below), ["c"]);
	assert_eq!(below.parent, Some((above.process, 0)));
	assert_eq!(below.argument_list[0], "bash");
	assert!(part_list.iter().all(Part::is_complete));
}

#[test]
fn rule_hears_who_started_what() {
	let project = project();
	let (sender, receiver) = channel();
	let told = Mutex::new(sender);
	let long_word = "x".repeat(100_000);
	let rule: StartRule = Arc::new(move |start| {
		let word_list = start
			.argument_list
			.iter()
			.map(|word| word.display().to_string())
			.collect();
		told.lock()
			.unwrap()
			.send(Heard {
				parent: start.parent,
				process: start.process,
				word_list,
			})
			.unwrap();
		false
	});
	let script = format!("cat a {long_word} '' 2>/dev/null; no-such-program 2>/dev/null; cat '' b");
	let cut = Cut {
		document_folder: None,
		start_rule: Some(rule),
	};
	let (_, report) = project.watched_as(
		|supervisor, journal| supervisor.expect_in_parts(journal, cut),
		project.shell(),
		&["-c", &script],
	);
	assert_eq!(report.part_list.len(), 1);
	let heard: Vec<Heard> = receiver.try_iter().collect();
	let [shell, first, last] = heard.as_slice() else {
		panic!("{heard:?}")
	};
	assert_eq!(
		shell.word_list,
		[
			project.shell().display().to_string(),
			"-c".to_owned(),
			script
		]
	);
	assert_eq!(first.word_list, ["cat", "a", &long_word, ""]);
	assert_eq!(first.parent, shell.process);
	assert_eq!(last.word_list, ["cat", "", "b"]);
}

#[test]
fn rule_reads_a_file_before_the_program_removes_it() {
	let project = project();
	let path = project.path("name");
	let seen: Arc<Mutex<Vec<String>>> = Arc::default();
	let list = Arc::clone(&seen);
	project.write("name", "a\n");
	let rule: StartRule = Arc::new(move |start| {
		if start.argument_list[0] == "rm" {
			list.lock()
				.unwrap()
				.push(fs::read_to_string(&path).unwrap());
		}
		start.argument_list[0] == "rm"
	});
	let report = divided(&project, rule, &GONE_AT_ONCE.replace("$1", "b"));
	assert_eq!(*seen.lock().unwrap(), ["b\n"]);
	assert_eq!(report.part_list.len(), 2);
	assert!(
		report.part_list[1]
			.trace
			.written_set
			.contains(&project.path("name"))
	);
}

#[test]
fn rule_that_panics_gives_no_part_and_nothing_is_complete() {
	let project = project();
	let rule: StartRule = Arc::new(|start| {
		assert!(start.argument_list[0] != "cat", "a rule with a mistake");
		true
	});
	let report = divided(&project, rule, "cat a; cat b; cat c");
	assert_eq!(report.part_list.len(), 2);
	for part in &report.part_list {
		assert!(!part.is_complete());
		assert!(part.look_map.is_empty());
	}
	assert_eq!(read_list(&project, &report.part_list[1]), ["a", "b", "c"]);
}

#[test]
fn file_of_the_started_program_counts_on_both_sides() {
	let project = project();
	let text = format!(
		"#!{shell}\nread -r line <b\n",
		shell = project.shell().display()
	);
	project.write("tool", &text);
	assert!(project.passes("chmod +x tool"));
	let rule: StartRule = Arc::new(|start| start.argument_list[0] == "./tool");
	let part_list = divided(&project, rule, "./tool; read -r line <a").part_list;
	assert_eq!(part_list.len(), 2);
	for part in &part_list {
		assert_eq!(part.access(&project.path("tool")), Some(Access::Read));
	}
	assert_eq!(read_list(&project, &part_list[0]), ["a"]);
	assert_eq!(read_list(&project, &part_list[1]), ["b"]);
}

#[test]
fn started_test_runner_is_told_on_both_sides() {
	let project = project();
	let text = format!(
		"#!{shell}\nread -r line <b\n",
		shell = project.shell().display()
	);
	project.write("pytest", &text);
	assert!(project.passes("chmod +x pytest"));
	let rule: StartRule = Arc::new(|start| start.argument_list[0] == "./pytest");
	let part_list = divided(&project, rule, "./pytest --lf; read -r line <a").part_list;
	let told_list: Vec<Vec<TestCall>> = part_list
		.iter()
		.map(|part| part.trace.test_call_list.clone())
		.collect();
	let call = TestCall {
		added_option: None,
		word_list: ["./pytest", "--lf"].map(str::to_owned).to_vec(),
	};
	assert_eq!(told_list, [vec![call.clone()], vec![call]]);
}
