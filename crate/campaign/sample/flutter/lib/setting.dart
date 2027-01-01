import 'package:flutter/material.dart';

class Setting extends StatefulWidget {
  const Setting({super.key, this.isDark = false});

  final bool isDark;

  @override
  State<Setting> createState() => _SettingState();
}

class _SettingState extends State<Setting> {
  late bool _isDark = widget.isDark;
  double _size = 12;

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Switch(
          value: _isDark,
          onChanged: (isDark) => setState(() => _isDark = isDark),
        ),
        Text(_isDark ? 'dark' : 'light'),
        Slider(
          min: 8,
          max: 24,
          divisions: 4,
          value: _size,
          onChanged: (size) => setState(() => _size = size),
        ),
        Text('sample', style: TextStyle(fontSize: _size)),
      ],
    );
  }
}
