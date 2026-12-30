use crate::{DirectiveKind, directive_list};

const HEAD_LIST: &[(&str, &str)] = &[
	("", ""),
	("import 'a.dart';", "import a.dart"),
	("import \"a.dart\" as a show B, C hide D;", "import a.dart"),
	("import 'a.dart' deferred as a;", "import a.dart"),
	("export 'a.dart' show A;", "export a.dart"),
	("part 'a.g.dart';", "part a.g.dart"),
	("part of 'a.dart';", "of a.dart"),
	("part of a.b.c;", "of "),
	("library;\nimport 'a';", "import a"),
	("library a.b;\nimport 'a';", "import a"),
	("import augment 'a';", "import a"),
	("augment library 'a';", "of a"),
	(
		"import 'a' if (dart.library.io) 'b' if (dart.library.html == 'x') 'c' if (q) 'd' as z;",
		"import a|b|c|d",
	),
	("part 'a' if (x) 'b';", "part a|b"),
	("\u{feff}import 'a';", "import a"),
	("#!/usr/bin/env dart 'x\nimport 'a';", "import a"),
	("/* a /* import 'x'; */ */ import 'a';", "import a"),
	("/**/import/**/'a'/***/;", "import a"),
	("// import 'x';\nimport 'a';", "import a"),
	("// x\rimport 'a';", "import a"),
	("/// import 'x';\r\nimport 'a';\r\n", "import a"),
	("@a import 'a';", "import a"),
	(
		"@A(\"import 'x';)\", [1], {'b': ')'}) import 'a';",
		"import a",
	),
	("@a.b.C<Map<int, D>>.new(1) @e import 'a';", "import a"),
	("@TestOn('vm')\nlibrary;\nimport 'a';", "import a"),
	("import r'a$b\\c';", "import a$b\\c"),
	("import '''a''';", "import a"),
	("import \"\"\"\na\"\"\";", "import a"),
	("import r\"\"\"a'\"b\"\"\";", "import a'\"b"),
	("import 'a' '/' \"b\" r'c';", "import a/bc"),
	(
		"import 'a\\x2Fb\\u002Fc\\u{2f}d\\'\\$';",
		"import a/b/c/d'$",
	),
	("@A('${f('}', {1: \"${'x'}\"})} )') import 'a';", "import a"),
	("import 'a'; class B {} import 'c';", "import a"),
	("import 'a'; @c void main() {}", "import a"),
	("import 'a'; (int, int) pair() => (1, 2);", "import a"),
	("import 'a'; import() {}", "import a"),
	("import 'a'; part = 3;", "import a"),
	("import 'a'; library() => 1;", "import a"),
	("import 'a'; library value = b();", "import a"),
	("import 'a'; augment class B {}", "import a"),
	("import 'a'; var b = 'never closed", "import a"),
];

fn shown(text: &str) -> String {
	directive_list(text).map_or_else(
		|| "unreadable".to_owned(),
		|found_list| {
			found_list
				.iter()
				.map(|directive| {
					let kind = match directive.kind {
						DirectiveKind::Export => "export",
						DirectiveKind::Import => "import",
						DirectiveKind::Part => "part",
						DirectiveKind::PartOf => "of",
					};
					format!("{kind} {list}", list = directive.uri_list.join("|"))
				})
				.collect::<Vec<_>>()
				.join(", ")
		},
	)
}

#[test]
fn head_of_a_file_names_what_it_reaches() {
	for (text, expected) in HEAD_LIST {
		assert_eq!(shown(text), *expected, "{text}");
	}
}

#[test]
fn head_that_cannot_be_read_is_told() {
	for text in [
		"import 'a.dart",
		"import 'a.dart\n';",
		"import '''a.dart';",
		"import 'a.dart'",
		"import 'a.dart'\nimport 'b.dart';",
		"import 'a.dart'\nvoid main() {}",
		"import 'a$b';",
		"import 'a${b}';",
		"import 'a${b;",
		"import 'a' if (b 'c';",
		"import 'a' if (b);",
		"import '\\u{zz}';",
		"/* /* */ import 'a';",
		"@A( import 'a';",
		"@A<B import 'a';",
		"@ import 'a';",
		"; import 'a';",
		"'x' import 'a';",
		"part of a.;",
	] {
		assert_eq!(shown(text), "unreadable", "{text}");
	}
}

#[test]
fn hostile_text_ends() {
	let many = 20_000;
	for part in [
		"/*",
		"'${",
		"@A(",
		"@A<",
		"import 'a'",
		"\"\"\"",
		"library ",
		"import 'a' if (",
	] {
		drop(directive_list(&part.repeat(many)));
	}
	let whole = format!("import 'a'; {rest}", rest = "\"".repeat(many));
	assert_eq!(shown(&whole), "unreadable");
}
