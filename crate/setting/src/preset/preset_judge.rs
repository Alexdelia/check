use crate::preset::preset_tool::PresetTool;
use crate::{Kind, PresetFile, PresetInput, PresetReach};

pub(crate) type Plain = fn(&PresetInput<'_>) -> Result<Kind, String>;
pub(crate) type Reach = fn(&PresetFile, &PresetInput<'_>) -> PresetReach;
pub(crate) type Templated = fn(&PresetTool, &PresetInput<'_>) -> Result<Kind, String>;

#[derive(Clone, Copy, Debug)]
pub struct PresetJudge {
	build: PresetBuild,
	reach: Reach,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PresetBuild {
	Plain(Plain),
	Tool(Templated, &'static PresetTool),
}

impl PresetJudge {
	pub(crate) fn kind(&self, input: &PresetInput<'_>) -> Result<Kind, String> {
		match self.build {
			PresetBuild::Plain(build) => build(input),
			PresetBuild::Tool(build, tool) => build(tool, input),
		}
	}

	pub(crate) const fn new(build: PresetBuild, reach: Reach) -> Self {
		Self { build, reach }
	}

	pub(crate) fn reach(&self, file: &PresetFile, input: &PresetInput<'_>) -> PresetReach {
		(self.reach)(file, input)
	}

	pub(crate) const fn tool(&self) -> Option<&'static PresetTool> {
		match self.build {
			PresetBuild::Plain(_) => None,
			PresetBuild::Tool(_, tool) => Some(tool),
		}
	}
}
