use serde_json::{Value, json};

use super::yaml_text::read_yaml;

fn yaml_value(text: &str) -> Result<Value, String> {
	let reading = read_yaml(text);
	reading
		.lost_list
		.first()
		.map_or(Ok(reading.value), |lost| Err(lost.cause.clone()))
}

#[test]
fn a_hook_file_as_people_write_it() {
	let text = r#"---
# every hook
default_stages: [pre-commit, "pre-push"]
exclude: '^it''s/' # why
repos:
- repo: https://example.invalid/hooks
  rev: v1.2.3
  hooks:
    - id: typos
      args: ["--config", 'a, b.toml']
    - id: other
      args:
        - --flag=#1
        - "tab\there"
      pass_filenames: false
      empty:
- repo: local
  hooks: []
"#;
	assert_eq!(
		yaml_value(text),
		Ok(json!({
			"default_stages": ["pre-commit", "pre-push"],
			"exclude": "^it's/",
			"repos": [
				{
					"repo": "https://example.invalid/hooks",
					"rev": "v1.2.3",
					"hooks": [
						{"id": "typos", "args": ["--config", "a, b.toml"]},
						{
							"id": "other",
							"args": ["--flag=#1", "tab\there"],
							"pass_filenames": false,
							"empty": null,
						},
					],
				},
				{"repo": "local", "hooks": []},
			],
		}))
	);
}

#[test]
fn a_text_block_keeps_its_lines() {
	let text = "\
a: | # why
  (?x)^(
    b \"c\"  # part of it

    d\\.e
  )$

f:
  - g: |-
      1
      2
    h: 3
  - >-
    one
    two

    three
";
	assert_eq!(
		yaml_value(text),
		Ok(json!({
			"a": "(?x)^(\n  b \"c\"  # part of it\n\n  d\\.e\n)$\n",
			"f": [{"g": "1\n2", "h": 3_i32}, "one two\nthree"],
		}))
	);
}

#[test]
fn an_empty_text_block_holds_nothing() {
	assert_eq!(yaml_value("a: |\nb: 1\n"), Ok(json!({"a": "", "b": 1_i32})));
	assert_eq!(yaml_value("a: >"), Ok(json!({"a": ""})));
}

#[test]
fn json_under_comment_lines() {
	assert_eq!(
		yaml_value("# generated\n{\"repos\": [\n  {\"a\": \"#1\"}\n]}\n"),
		Ok(json!({"repos": [{"a": "#1"}]}))
	);
}

#[test]
fn an_empty_text_holds_nothing() {
	assert_eq!(yaml_value("# only this\n"), Ok(json!(null)));
}

#[test]
fn what_is_not_understood_names_its_line() {
	for (text, line) in [
		("a: 1\nb: |2\n  text\n", 2_i32),
		("a: *lost\n", 1_i32),
		("a: !tag x\n", 1_i32),
		("a: 1\nb: {c: 1\n", 2_i32),
		("a: [b c: 1]\n", 1_i32),
		("a: b: c\n", 1_i32),
		("a: \"b\\.c\"\n", 1_i32),
		("a: 'open\n", 1_i32),
		("a: 1\n    b: 2\n", 2_i32),
	] {
		let error = yaml_value(text).expect_err(text);
		assert!(error.starts_with(&format!("line {line} ")), "{error}");
	}
}

#[test]
fn a_list_or_a_map_may_go_over_several_lines() {
	let text = r#"
args: [
  --one,   # the first
  "two, 2",

  'three',
]
map: {id: a, args: [b, {c: 1}],
  "d": 'e', f: , g}
hooks:
  - {id: flow, entry: grep -v x}
  - { id: "other",
      files: "^a\\.b$" }
"#;
	assert_eq!(
		yaml_value(text),
		Ok(json!({
			"args": ["--one", "two, 2", "three"],
			"map": {"id": "a", "args": ["b", {"c": 1_i32}], "d": "e", "f": null, "g": null},
			"hooks": [
				{"id": "flow", "entry": "grep -v x"},
				{"id": "other", "files": "^a\\.b$"},
			],
		}))
	);
}

#[test]
fn a_text_may_go_over_several_lines() {
	let text = r#"
plain: bash -c
  'cd x'
  && y

  z
quoted: "one \
  two
  three\n\x41

  four"
single: 'it''s
  # here'
last: x # why
..."#;
	assert_eq!(
		yaml_value(text),
		Ok(json!({
			"plain": "bash -c 'cd x' && y\nz",
			"quoted": "one two three\nA\nfour",
			"single": "it's # here",
			"last": "x",
		}))
	);
}

#[test]
fn a_name_stands_for_what_it_marks() {
	let text = "\
exclude: &skip ^vendor/
base: &base
  language: system
  types: &type [rust]
list: &list
- a
hooks:
- id: one
  <<: *base
  exclude: *skip # why
- &two
  id: two
  types: *type
- *two
- id: three
  args: [*skip, b]
  language: script
  <<: *base
again: *list
";
	assert_eq!(
		yaml_value(text),
		Ok(json!({
			"exclude": "^vendor/",
			"base": {"language": "system", "types": ["rust"]},
			"list": ["a"],
			"hooks": [
				{"id": "one", "language": "system", "types": ["rust"], "exclude": "^vendor/"},
				{"id": "two", "types": ["rust"]},
				{"id": "two", "types": ["rust"]},
				{"id": "three", "args": ["^vendor/", "b"], "language": "script", "types": ["rust"]},
			],
			"again": ["a"],
		}))
	);
}

#[test]
fn what_is_not_understood_loses_only_its_own_hook() {
	let text = "\
exclude: !odd x
repos:
- repo: local
  hooks:
  - id: before
  - id: odd
    args: !odd
      - x
    files: y
  - name: nobody
  - id: open
    entry: 'open
  - id: after
- repo: remote
- repo: last
  hooks:
  - id: end
";
	let reading = read_yaml(text);
	assert_eq!(
		reading.value,
		json!({
			"repos": [
				{"repo": "local", "hooks": [{"id": "before"}, {"id": "after"}]},
				{"repo": "last", "hooks": [{"id": "end"}]},
			],
		})
	);
	let cause_list: Vec<&str> = reading
		.lost_list
		.iter()
		.map(|lost| lost.cause.as_str())
		.collect();
	assert_eq!(
		cause_list,
		[
			"line 1 is not understood: exclude: !odd x",
			"line 7 is not understood: args: !odd",
			"line 10 holds no `id`",
			"line 12 is not understood: entry: 'open",
			"line 14 holds no `hooks`",
		]
	);
}
