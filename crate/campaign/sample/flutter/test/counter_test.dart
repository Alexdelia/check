import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:sample/counter.dart';

import 'shown.dart';

void main() {
  testWidgets('starts at 0', (tester) async {
    await show(tester, const Counter());
    expect(find.text('count: 0'), findsOneWidget);
  });

  testWidgets('starts where it is told', (tester) async {
    await show(tester, const Counter(start: 2));
    expect(find.text('count: 2'), findsOneWidget);
  });

  testWidgets('adds 1 per tap', (tester) async {
    await show(tester, const Counter());
    await tester.tap(find.text('add'));
    await tester.pump();
    expect(find.text('count: 1'), findsOneWidget);
  });

  testWidgets('is full at the limit', (tester) async {
    await show(tester, const Counter(start: 1, limit: 2));
    expect(find.text('full'), findsNothing);
    await tester.tap(find.text('add'));
    await tester.pump();
    expect(find.text('full'), findsOneWidget);
    expect(
      tester.widget<ElevatedButton>(find.byType(ElevatedButton)).onPressed,
      isNull,
    );
  });

  testWidgets('goes back to its start', (tester) async {
    await show(tester, const Counter(start: 1));
    await tester.tap(find.text('add'));
    await tester.pump();
    await tester.tap(find.text('reset'));
    await tester.pump();
    expect(find.text('count: 1'), findsOneWidget);
  });
}
