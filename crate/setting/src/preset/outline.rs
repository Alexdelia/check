use crate::{CacheRule, Kind, Preset, PresetFile, PresetInput, PresetReach, PresetUnit, Stage};

pub(super) type Build = fn(&PresetInput<'_>) -> Result<Kind, String>;

pub(super) const fn every_file(text: bool) -> PresetFile {
	PresetFile {
		text,
		..files(&["**"])
	}
}

pub(super) const fn files(include: &'static [&'static str]) -> PresetFile {
	PresetFile {
		exclude: &[],
		include,
		shebang: &[],
		text: false,
	}
}

pub(super) const fn per_file(
	name: &'static str,
	description: &'static str,
	build: Build,
) -> Preset {
	Preset {
		build,
		cache: CacheRule::Content,
		config_detect: &[],
		config_place: &[],
		description,
		detect: &[],
		env: &[],
		file: every_file(true),
		hint: None,
		lane: None,
		name,
		network: false,
		option: &[],
		program: None,
		reach: |_| PresetReach::default(),
		slot: None,
		stage: Stage::Commit,
		unit: PresetUnit::File,
	}
}

pub(super) const fn per_project(
	name: &'static str,
	description: &'static str,
	build: Build,
) -> Preset {
	Preset {
		file: every_file(false),
		stage: Stage::Push,
		unit: PresetUnit::Project,
		..per_file(name, description, build)
	}
}
