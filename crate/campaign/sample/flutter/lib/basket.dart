import 'package:flutter/material.dart';

import 'price.dart';

class Item {
  const Item(this.name, this.cent);

  final String name;
  final int cent;
}

class Basket extends StatelessWidget {
  const Basket({super.key, required this.itemList, this.percent = 0});

  final List<Item> itemList;
  final int percent;

  @override
  Widget build(BuildContext context) {
    if (itemList.isEmpty) {
      return const Text('nothing here');
    }
    final total = itemList.fold(0, (sum, item) => sum + item.cent);
    return Column(
      children: [
        for (final item in itemList)
          Text('${item.name}: ${priceText(item.cent)}'),
        Text('total: ${priceText(discounted(total, percent))}'),
        if (percent > 0) Text('you save $percent%'),
      ],
    );
  }
}
