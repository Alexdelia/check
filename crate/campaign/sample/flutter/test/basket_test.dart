import 'package:flutter_test/flutter_test.dart';
import 'package:sample/basket.dart';
import 'package:sample/price.dart';

import 'shown.dart';

const _bread = Item('bread', 250);
const _milk = Item('milk', 109);

void main() {
  testWidgets('says that it is empty', (tester) async {
    await show(tester, const Basket(itemList: []));
    expect(find.text('nothing here'), findsOneWidget);
  });

  testWidgets('shows each price', (tester) async {
    await show(tester, const Basket(itemList: [_bread, _milk]));
    expect(find.text('bread: 2.50 EUR'), findsOneWidget);
    expect(find.text('milk: 1.09 EUR'), findsOneWidget);
  });

  testWidgets('adds the prices', (tester) async {
    await show(tester, const Basket(itemList: [_bread, _milk]));
    expect(find.text('total: 3.59 EUR'), findsOneWidget);
  });

  testWidgets('takes the discount off', (tester) async {
    await show(tester, const Basket(itemList: [_bread], percent: 10));
    expect(find.text('total: 2.25 EUR'), findsOneWidget);
    expect(find.text('you save 10%'), findsOneWidget);
  });

  testWidgets('names no discount of 0', (tester) async {
    await show(tester, const Basket(itemList: [_bread]));
    expect(find.textContaining('save'), findsNothing);
  });

  testWidgets('writes 2 digits after the point', (tester) async {
    await show(tester, const Basket(itemList: [Item('gum', 5)]));
    expect(find.text('gum: ${priceText(5)}'), findsOneWidget);
    expect(priceText(5), '0.05 EUR');
  });
}
