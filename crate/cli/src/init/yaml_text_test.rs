use serde_json::json;

use super::yaml_text::yaml_value;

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
		("a: &anchor x\n", 1_i32),
		("a: 1\nb: {c: 1}\n", 2_i32),
		("a: 'open\n", 1_i32),
		("a: 1\n    b: 2\n", 2_i32),
	] {
		let error = yaml_value(text).expect_err(text);
		assert!(error.starts_with(&format!("line {line} ")), "{error}");
	}
}
