use std::collections::BTreeSet;
use std::fs;
use std::iter;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use capture::{Call, Capture as _, System};

use crate::project::Project;
use crate::repository_change::{
	QUESTION_LIST, SETUP, SHORT_LIST, SHORT_QUESTION_LIST, WHOLE_LIST,
};

const FULL: [&str; 2] = ["run", "full"];
const THREAD_COUNT: usize = 8;
#[derive(Debug, Default)]
struct Count {
	held: usize,
	needed: usize,
	needless: usize,
	wrong_list: Vec<String>,
}

struct Walk {
	project: Project,
	question_list: Vec<&'static str>,
}

impl Walk {
	fn answer_list(&self) -> Vec<String> {
		self.question_list
			.iter()
			.map(|question| {
				let captured = self.shell(&format!("GIT_OPTIONAL_LOCKS=0 git {question}"));
				format!(
					"{code:?} {text}",
					code = captured.0,
					text = String::from_utf8_lossy(&captured.1)
				)
			})
			.collect()
	}

	fn new(question_list: &[&'static str]) -> Self {
		let setting: String = question_list
			.iter()
			.enumerate()
			.map(|(number, question)| {
				let word_list: Vec<String> = iter::once(number.to_string())
					.chain(question.split(' ').map(ToOwned::to_owned))
					.collect();
				format!("[check.q{number}]\ncommand = {command:?}\n", command = [vec!["asks".to_owned()], word_list].concat())
			})
			.collect();
		let project = Project::new(&setting);
		project.tool(
			"asks",
			"echo \"$1\" >>\"$top/asked.log\"; shift; git \"$@\" >/dev/null 2>&1; exit 0",
		);
		project.tool("monitor", "printf 'token\\0/\\0'");
		let walk = Self {
			project,
			question_list: question_list.to_vec(),
		};
		assert_eq!(walk.shell(SETUP).0, Some(0_i32));
		walk
	}

	fn run_set(&self) -> BTreeSet<usize> {
		let log = self.project.path("asked.log");
		drop(fs::remove_file(&log));
		let shown = self.project.shown(&FULL);
		assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
		fs::read_to_string(log)
			.unwrap_or_default()
			.lines()
			.map(|line| line.parse().unwrap())
			.collect()
	}

	fn shell(&self, script: &str) -> (Option<i32>, Vec<u8>) {
		let known = self.project.call(&[]);
		let call = known
			.env_list()
			.iter()
			.fold(
				Call::new("bash", self.project.root()).env_clear(),
				|call, entry| call.env(&entry.name, entry.value.clone().unwrap_or_default()),
			)
			.argument_list(["-e", "-c", script]);
		let captured = System.run(&call).unwrap();
		(captured.code, captured.stdout)
	}
}

fn change_walked(question_list: &[&'static str], name: &str, script: &str) -> Count {
	let walk = Walk::new(question_list);
	assert_eq!(walk.run_set().len(), question_list.len());
	assert_eq!(walk.run_set(), BTreeSet::new(), "{name}");
	let before = walk.answer_list();
	assert_eq!(walk.shell(script).0, Some(0_i32), "{name}");
	let after = walk.answer_list();
	let run_set = walk.run_set();
	let mut count = Count::default();
	for (number, question) in question_list.iter().enumerate() {
		let has_changed = before.get(number) != after.get(number);
		match (has_changed, run_set.contains(&number)) {
			(true, false) => count.wrong_list.push(format!("{name}: {question}")),
			(true, true) => count.needed += 1,
			(false, true) => {
				println!("needless: {name}: {question}");
				count.needless += 1;
			}
			(false, false) => count.held += 1,
		}
	}
	count
}

fn walked(question_list: &[&'static str], change_list: &[(&str, &str)]) -> Count {
	let next = AtomicUsize::new(0);
	let whole = Mutex::new(Count::default());
	thread::scope(|scope| {
		let walker = || {
				while let Some((name, script)) = change_list.get(next.fetch_add(1, Ordering::Relaxed))
				{
					let count = change_walked(question_list, name, script);
					let mut known = whole.lock().unwrap();
					known.held += count.held;
					known.needed += count.needed;
					known.needless += count.needless;
					known.wrong_list.extend(count.wrong_list);
				}
		};
		let handle_list: Vec<_> = (0..THREAD_COUNT).map(|_| scope.spawn(walker)).collect();
		for handle in handle_list {
			handle.join().unwrap();
		}
	});
	let count = whole.into_inner().unwrap();
	assert_eq!(count.wrong_list, Vec::<String>::new());
	count
}

#[test]
fn no_record_outlives_a_changed_answer_of_git() {
	let count = walked(&SHORT_QUESTION_LIST, &SHORT_LIST);
	assert!(count.held > count.needless, "{count:?}");
}

#[test]
#[ignore = "walks every change, 36 projects"]
fn no_record_outlives_any_change_of_the_repository() {
	println!("{count:?}", count = walked(&QUESTION_LIST, &WHOLE_LIST));
}
