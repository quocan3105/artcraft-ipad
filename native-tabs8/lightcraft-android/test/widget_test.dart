import 'package:flutter_test/flutter_test.dart';
import 'package:lightcraft_tabs8/main.dart';

void main() {
  testWidgets('LightCraft S8 develop workspace renders controls', (tester) async {
    await tester.pumpWidget(const LightCraftS8App());
    expect(find.text('LightCraft S8'), findsOneWidget);
    expect(find.text('FILM PRESETS'), findsOneWidget);
  });
}
