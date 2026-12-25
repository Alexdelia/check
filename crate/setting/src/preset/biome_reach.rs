use std::path::Path;

use serde_json::{Map, Value};

use crate::preset::biome_extend::extends_a_package;
use crate::preset::jsonc::parsed;
use crate::preset::nearest_config::NearestConfig;
use crate::preset::web::EXTEND;
use crate::{PresetInput, PresetReach};

const LOCAL_DOMAIN_LIST: &[&str] = &[
	"biomePlugin",
	"drizzle",
	"next",
	"playwright",
	"qwik",
	"react",
	"solid",
	"svelte",
	"tailwind",
	"test",
	"turborepo",
	"vue",
];
const ONLY_FLAG: &str = "--only";
const PLUGIN: &str = "grit";
const PROJECT_RULE_LIST: &[&str] = &[
	"noDeprecatedImports",
	"noDuplicateExports",
	"noImportCycles",
	"noPrivateImports",
	"noSelfImport",
	"noUndeclaredClasses",
	"noUndeclaredCustomProperties",
	"noUndeclaredDependencies",
	"noUnresolvedDefaultImport",
	"noUnresolvedImports",
	"noUntrustedLicenses",
	"noUnusedClasses",
	"noUselessReExportAll",
	"useImportExtensions",
	"useJsonImportAttributes",
	"useValidNamespaceImports",
];
const TYPE_RULE_LIST: &[&str] = &[
	"noArrayDelete",
	"noBaseToString",
	"noFloatingPromises",
	"noMeaninglessVoidOperator",
	"noMisleadingReturnType",
	"noMisusedPromises",
	"noMisusedSpread",
	"noUnnecessaryConditions",
	"noUnsafePlusOperands",
	"noUnsafeReturn",
	"noUnsafeUnaryMinus",
	"noUselessDefaultAssignment",
	"noUselessTypeAssertion",
	"noUselessTypeConversion",
	"useArrayFind",
	"useArraySortCompare",
	"useAwaitThenable",
	"useConsistentEnumValueType",
	"useDisposables",
	"useExhaustiveSwitchCases",
	"useIncludes",
	"useNullishCoalescing",
	"useRegexpExec",
	"useStrictBooleanExpressions",
	"useStringStartsEndsWith",
];

pub(super) fn format_reach(input: &PresetInput<'_>) -> PresetReach {
	reach(input, extends_a_package)
}

pub(super) fn lint_reach(input: &PresetInput<'_>) -> PresetReach {
	let is_narrowed = input
		.argument
		.is_some_and(|argument| argument.iter().any(|text| text.starts_with(ONLY_FLAG)));
	if is_narrowed {
		return PresetReach::every_file();
	}
	reach(input, |config| {
		extends_a_package(config) || crosses_file(config)
	})
}

fn crosses_file(value: &Value) -> bool {
	match value {
		Value::Array(list) => list.iter().any(crosses_file),
		Value::Object(map) => map.iter().any(|(key, inner)| match key.as_str() {
			"all" => inner == true || crosses_file(inner),
			"domains" => inner.as_object().is_none_or(turns_on_a_domain),
			"preset" => inner == "all" || crosses_file(inner),
			name if PROJECT_RULE_LIST.contains(&name) || TYPE_RULE_LIST.contains(&name) => {
				!is_off(inner)
			}
			_ => crosses_file(inner),
		}),
		Value::Bool(_) | Value::Null | Value::Number(_) | Value::String(_) => false,
	}
}

fn is_off(rule: &Value) -> bool {
	rule == "off" || rule.get("level").is_some_and(|level| level == "off")
}

fn is_plugin(path: &Path) -> bool {
	path.extension().is_some_and(|kind| kind == PLUGIN)
}

fn reach(input: &PresetInput<'_>, crosses: impl Fn(&Value) -> bool) -> PresetReach {
	let reads_other_files = |config: &NearestConfig| {
		!is_plugin(&config.path) && parsed(&config.text).is_none_or(|value| crosses(&value))
	};
	if EXTEND.whole_list(input).iter().any(reads_other_files) {
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}

fn turns_on_a_domain(domain_map: &Map<String, Value>) -> bool {
	domain_map
		.iter()
		.any(|(name, level)| !LOCAL_DOMAIN_LIST.contains(&name.as_str()) && level != "none")
}
