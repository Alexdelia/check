import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:sample/sign_in.dart';

import 'shown.dart';

void main() {
  Future<List<String>> sent(WidgetTester tester, String name) async {
    final nameList = <String>[];
    await show(tester, SignIn(onName: nameList.add));
    await tester.enterText(find.byType(TextFormField), name);
    await tester.tap(find.text('sign in'));
    await tester.pump();
    return nameList;
  }

  testWidgets('refuses an empty name', (tester) async {
    expect(await sent(tester, ''), isEmpty);
    expect(find.text('a name is needed'), findsOneWidget);
  });

  testWidgets('refuses a name of spaces', (tester) async {
    expect(await sent(tester, '   '), isEmpty);
    expect(find.text('a name is needed'), findsOneWidget);
  });

  testWidgets('refuses a short name', (tester) async {
    expect(await sent(tester, 'ab'), isEmpty);
    expect(find.text('too short'), findsOneWidget);
  });

  testWidgets('takes a name of 3 letters', (tester) async {
    expect(await sent(tester, 'abc'), ['abc']);
  });

  testWidgets('sends the name without spaces', (tester) async {
    expect(await sent(tester, ' someone '), ['someone']);
  });
}
