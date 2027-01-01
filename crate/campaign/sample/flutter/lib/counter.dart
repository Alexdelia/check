import 'package:flutter/material.dart';

class Counter extends StatefulWidget {
  const Counter({super.key, this.start = 0, this.limit = 3});

  final int start;
  final int limit;

  @override
  State<Counter> createState() => _CounterState();
}

class _CounterState extends State<Counter> {
  late int _count = widget.start;

  void _add() {
    if (_count < widget.limit) {
      setState(() => _count += 1);
    }
  }

  void _reset() => setState(() => _count = widget.start);

  @override
  Widget build(BuildContext context) {
    final isFull = _count >= widget.limit;
    return Column(
      children: [
        Text('count: $_count'),
        if (isFull) const Text('full'),
        ElevatedButton(
          onPressed: isFull ? null : _add,
          child: const Text('add'),
        ),
        TextButton(onPressed: _reset, child: const Text('reset')),
      ],
    );
  }
}
