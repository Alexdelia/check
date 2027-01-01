import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:sample/setting.dart';

import 'shown.dart';

void main() {
  double size(WidgetTester tester) =>
      tester.widget<Text>(find.text('sample')).style!.fontSize!;

  testWidgets('is light at first', (tester) async {
    await show(tester, const Setting());
    expect(find.text('light'), findsOneWidget);
  });

  testWidgets('is dark when told', (tester) async {
    await show(tester, const Setting(isDark: true));
    expect(find.text('dark'), findsOneWidget);
  });

  testWidgets('switches to dark', (tester) async {
    await show(tester, const Setting());
    await tester.tap(find.byType(Switch));
    await tester.pump();
    expect(find.text('dark'), findsOneWidget);
  });

  testWidgets('shows the text at 12', (tester) async {
    await show(tester, const Setting());
    expect(size(tester), 12);
  });
}
