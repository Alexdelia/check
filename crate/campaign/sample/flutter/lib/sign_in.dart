import 'package:flutter/material.dart';

String? nameTrouble(String? name) {
  final known = name?.trim() ?? '';
  if (known.isEmpty) {
    return 'a name is needed';
  }
  return known.length < 3 ? 'too short' : null;
}

class SignIn extends StatefulWidget {
  const SignIn({super.key, required this.onName});

  final ValueChanged<String> onName;

  @override
  State<SignIn> createState() => _SignInState();
}

class _SignInState extends State<SignIn> {
  final _form = GlobalKey<FormState>();
  String _name = '';

  void _send() {
    if (_form.currentState!.validate()) {
      _form.currentState!.save();
      widget.onName(_name);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Form(
      key: _form,
      child: Column(
        children: [
          TextFormField(
            validator: nameTrouble,
            onSaved: (name) => _name = name!.trim(),
          ),
          ElevatedButton(onPressed: _send, child: const Text('sign in')),
        ],
      ),
    );
  }
}
