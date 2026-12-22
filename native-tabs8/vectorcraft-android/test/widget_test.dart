import 'package:flutter_test/flutter_test.dart';
import 'package:vectorcraft_tabs8/main.dart';

void main() {
  testWidgets('VectorCraft S8 workspace renders tool rail and appearance panel', (tester) async {
    await tester.pumpWidget(const VectorCraftS8App());
    expect(find.text('VectorCraft S8'), findsOneWidget);
    expect(find.text('APPEARANCE (FILL & STROKE)'), findsOneWidget);
  });
}
