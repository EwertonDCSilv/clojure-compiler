// Renderer tests: a fixed UiScreen tree is rendered without any network access.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:flutter_web/main.dart';
import 'package:flutter_web/proto/widgets.pb.dart';

UiNode text(String value) => UiNode(kind: NodeKind.NODE_TEXT, text: value);

UiNode button(String label, UiAction action) =>
    UiNode(kind: NodeKind.NODE_BUTTON, text: label, action: action);

Future<void> pumpTree(WidgetTester tester, UiNode root, WidgetRenderer renderer) {
  return tester.pumpWidget(
    MaterialApp(home: Scaffold(body: renderer.render(root))),
  );
}

void main() {
  testWidgets('renders texts and buttons from a widget tree', (tester) async {
    final root = UiNode(
      kind: NodeKind.NODE_COLUMN,
      children: [
        text('Server-driven UI'),
        UiNode(kind: NodeKind.NODE_CARD, children: [text('Inside a card')]),
        button('Ver arquitetura', UiAction.ACTION_DETAILS),
      ],
    );

    await pumpTree(tester, root, WidgetRenderer(onAction: (_) {}));

    expect(find.text('Server-driven UI'), findsOneWidget);
    expect(find.text('Inside a card'), findsOneWidget);
    expect(find.text('Ver arquitetura'), findsOneWidget);
  });

  testWidgets('buttons report their action', (tester) async {
    final actions = <UiAction>[];
    final root = UiNode(
      kind: NodeKind.NODE_COLUMN,
      children: [button('Recarregar', UiAction.ACTION_RELOAD)],
    );

    await pumpTree(tester, root, WidgetRenderer(onAction: actions.add));
    await tester.tap(find.text('Recarregar'));

    expect(actions, [UiAction.ACTION_RELOAD]);
  });

  testWidgets('unsupported actions leave the button disabled', (tester) async {
    final root = UiNode(
      kind: NodeKind.NODE_COLUMN,
      children: [button('Sem ação', UiAction.ACTION_UNSPECIFIED)],
    );

    await pumpTree(tester, root, WidgetRenderer(onAction: (_) {}));

    final widget = tester.widget<FilledButton>(find.byType(FilledButton));
    expect(widget.onPressed, isNull);
  });
}
