String priceText(int cent) {
  final whole = cent ~/ 100;
  final rest = (cent % 100).toString().padLeft(2, '0');
  return '$whole.$rest EUR';
}

int discounted(int cent, int percent) => cent - cent * percent ~/ 100;
