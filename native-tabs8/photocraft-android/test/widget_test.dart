import 'package:flutter_test/flutter_test.dart';
import 'package:photocraft_tabs8/main.dart';

void main() {
  testWidgets('PhotoCraft S8 workspace renders toolbar and layers panel', (tester) async {
    await tester.pumpWidget(const PhotoCraftS8App());
    expect(find.text('PhotoCraft S8'), findsOneWidget);
    expect(find.text('LAYERS'), findsOneWidget);
  });
}
