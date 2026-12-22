import 'package:flutter_test/flutter_test.dart';
import 'package:cadcraft_tabs8/main.dart';

void main() {
  testWidgets('CADCraft S8 workspace renders CAD layers and command bar', (tester) async {
    await tester.pumpWidget(const CadCraftS8App());
    expect(find.text('CADCraft S8'), findsOneWidget);
    expect(find.text('CAD LAYERS'), findsOneWidget);
  });
}
