use std::path::Path;

use setting::load;

use crate::slot_demand::SlotDemand;

fn demand(text: &str) -> SlotDemand {
	let project = load(Path::new("check.toml"), &|path| {
		Ok((path == Path::new("check.toml")).then(|| text.to_owned()))
	})
	.unwrap_or_else(|error| panic!("{error:?}"));
	SlotDemand::of(project.check_list.first().unwrap())
}

#[test]
fn default_of_a_cargo_preset_widens() {
	for name in ["clippy", "coverage", "doctest", "rustdoc", "test"] {
		assert_eq!(
			demand(&format!("preset = [\"{name}\"]\n")),
			SlotDemand {
				count: 4,
				widens: true
			},
			"{name}"
		);
	}
}

#[test]
fn written_slot_never_widens() {
	for (text, count) in [
		("[check.x]\ncommand = [\"x\"]\ninput = [\"**\"]\n", 1),
		(
			"[check.x]\ncommand = [\"x\"]\ninput = [\"**\"]\nslot = 3\n",
			3,
		),
	] {
		assert_eq!(
			demand(text),
			SlotDemand {
				count,
				widens: false
			},
			"{text}"
		);
	}
}

#[test]
fn slot_written_on_a_cargo_preset_counts_for_nothing() {
	for name in ["clippy", "test"] {
		assert_eq!(
			demand(&format!("[check.{name}]\nslot = 2\n")),
			SlotDemand {
				count: 4,
				widens: true
			},
			"{name}"
		);
	}
}
