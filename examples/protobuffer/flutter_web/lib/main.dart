import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import 'proto/widgets.pb.dart';

// ==========================================
// CONFIGURATION
// ==========================================

const String baseUrl = String.fromEnvironment(
  'API_URL',
  defaultValue: 'http://127.0.0.1:18081',
);

const String homeEndpoint = '/v2/screen';
const String detailsEndpoint = '/v2/screen/details';

const Color defaultPurple = Color(0xFF820AD1);
const Color defaultBackground = Color(0xFFF6F4F8);

const int maxPayloadSize = 1024 * 1024;
const int maxWidgetDepth = 32;
const int maxWidgetCount = 2000;

// ==========================================
// APPLICATION
// ==========================================

void main() {
  runApp(const NativeApp());
}

class NativeApp extends StatelessWidget {
  const NativeApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      title: 'Native Clojure',
      theme: ThemeData(colorSchemeSeed: defaultPurple, useMaterial3: true),
      home: const NativeScreen(),
    );
  }
}

// ==========================================
// HTTP + PROTOBUF CLIENT
// ==========================================

class NativeApi {
  static Future<UiScreen> fetchScreen(String endpoint) async {
    final response = await http
        .get(
          Uri.parse('$baseUrl$endpoint'),
          headers: {'Accept': 'application/x-protobuf'},
        )
        .timeout(const Duration(seconds: 10));

    if (response.statusCode != 200) {
      throw Exception('HTTP ${response.statusCode}');
    }

    final contentType = response.headers['content-type'] ?? '';

    if (!contentType.contains('application/x-protobuf')) {
      throw Exception('Invalid content type: $contentType');
    }

    final bytes = response.bodyBytes;

    if (bytes.length > maxPayloadSize) {
      throw Exception('Payload exceeds size limit');
    }

    final screen = UiScreen.fromBuffer(bytes);

    if (screen.version != 2) {
      throw Exception('Unsupported UI version: ${screen.version}');
    }

    if (!screen.hasRoot()) {
      throw Exception('Screen has no root widget');
    }

    debugPrint(
      '[Native UI] '
      'screen=${screen.id} '
      'version=${screen.version} '
      'payload=${bytes.length} bytes',
    );

    return screen;
  }
}

// ==========================================
// DYNAMIC WIDGET RENDERER
// ==========================================

class WidgetRenderer {
  final void Function(UiAction) onAction;

  int _widgetCount = 0;

  WidgetRenderer({required this.onAction});

  // ========================================
  // PROPERTY CONVERSION
  // ========================================

  Color color(int value, Color fallback) {
    if (value == 0) {
      return fallback;
    }

    return Color(value);
  }

  double dimension(int value, {double fallback = 0, double maximum = 128}) {
    if (value == 0) {
      return fallback;
    }

    return value.clamp(0, maximum).toDouble();
  }

  double spacing(UiNode node) {
    return dimension(node.spacing);
  }

  double padding(UiNode node) {
    return dimension(node.padding);
  }

  double radius(UiNode node) {
    return dimension(node.radius, fallback: 12);
  }

  // ========================================
  // RECURSIVE CHILD RENDERING
  // ========================================

  List<Widget> renderChildren(
    UiNode node,
    int depth, {
    bool verticalSpacing = true,
  }) {
    final widgets = <Widget>[];

    for (var i = 0; i < node.children.length; i++) {
      if (_widgetCount >= maxWidgetCount) {
        break;
      }

      if (verticalSpacing && i > 0) {
        widgets.add(SizedBox(height: spacing(node)));
      }

      widgets.add(_render(node.children[i], depth + 1));
    }

    return widgets;
  }

  // ========================================
  // ROOT RENDERING
  // ========================================

  Widget render(UiNode node) {
    _widgetCount = 0;

    return _render(node, 0);
  }

  // ========================================
  // WIDGET REGISTRY
  // ========================================

  Widget _render(UiNode node, int depth) {
    if (depth > maxWidgetDepth) {
      return const SizedBox.shrink();
    }

    if (_widgetCount >= maxWidgetCount) {
      return const SizedBox.shrink();
    }

    _widgetCount++;

    switch (node.kind) {
      case NodeKind.NODE_COLUMN:
        return renderColumn(node, depth);

      case NodeKind.NODE_ROW:
        return renderRow(node, depth);

      case NodeKind.NODE_TEXT:
        return renderText(node);

      case NodeKind.NODE_CARD:
        return renderCard(node, depth);

      case NodeKind.NODE_BUTTON:
        return renderButton(node);

      case NodeKind.NODE_SPACER:
        return renderSpacer(node);

      case NodeKind.NODE_CENTER:
        return renderCenter(node, depth);

      default:
        debugPrint('Unsupported widget: ${node.kind}');

        return const SizedBox.shrink();
    }
  }

  // ========================================
  // COLUMN
  // ========================================

  Widget renderColumn(UiNode node, int depth) {
    return Padding(
      padding: EdgeInsets.all(padding(node)),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: renderChildren(node, depth),
      ),
    );
  }

  // ========================================
  // ROW
  // Responsive layout
  // ========================================

  Widget renderRow(UiNode node, int depth) {
    return Padding(
      padding: EdgeInsets.all(padding(node)),
      child: Wrap(
        spacing: spacing(node),
        runSpacing: spacing(node),
        crossAxisAlignment: WrapCrossAlignment.center,
        children: renderChildren(node, depth, verticalSpacing: false),
      ),
    );
  }

  // ========================================
  // TEXT
  // ========================================

  Widget renderText(UiNode node) {
    final fontSize = dimension(node.fontSize, fallback: 16, maximum: 96);

    return Padding(
      padding: EdgeInsets.all(padding(node)),
      child: Text(
        node.text,
        softWrap: true,
        style: TextStyle(
          fontSize: fontSize,
          height: 1.35,
          color: color(node.colorArgb, Colors.black87),
          fontWeight: fontSize >= 24 ? FontWeight.w600 : FontWeight.w400,
        ),
      ),
    );
  }

  // ========================================
  // CARD
  // ========================================

  Widget renderCard(UiNode node, int depth) {
    return Container(
      width: double.infinity,
      padding: EdgeInsets.all(padding(node)),
      decoration: BoxDecoration(
        color: color(node.backgroundArgb, Colors.white),
        borderRadius: BorderRadius.circular(radius(node)),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withAlpha(10),
            blurRadius: 20,
            offset: const Offset(0, 4),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: renderChildren(node, depth),
      ),
    );
  }

  // ========================================
  // BUTTON
  // ========================================

  Widget renderButton(UiNode node) {
    final supportedAction =
        node.action == UiAction.ACTION_RELOAD ||
        node.action == UiAction.ACTION_HOME ||
        node.action == UiAction.ACTION_DETAILS;

    return FilledButton(
      onPressed: supportedAction ? () => onAction(node.action) : null,

      style: FilledButton.styleFrom(
        backgroundColor: color(node.backgroundArgb, defaultPurple),

        foregroundColor: color(node.colorArgb, Colors.white),

        padding: EdgeInsets.symmetric(
          horizontal: dimension(node.padding, fallback: 24),
          vertical: 18,
        ),

        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(radius(node)),
        ),
      ),

      child: Text(
        node.text,
        style: TextStyle(
          fontSize: dimension(node.fontSize, fallback: 16, maximum: 48),
          fontWeight: FontWeight.w500,
        ),
      ),
    );
  }

  // ========================================
  // SPACER
  // ========================================

  Widget renderSpacer(UiNode node) {
    return SizedBox(height: dimension(node.spacing, fallback: 16));
  }

  // ========================================
  // CENTER
  // ========================================

  Widget renderCenter(UiNode node, int depth) {
    return Center(
      child: Padding(
        padding: EdgeInsets.all(padding(node)),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.center,
          children: renderChildren(node, depth),
        ),
      ),
    );
  }
}

// ==========================================
// DYNAMIC SCREEN
// ==========================================

class NativeScreen extends StatefulWidget {
  const NativeScreen({super.key});

  @override
  State<NativeScreen> createState() => _NativeScreenState();
}

class _NativeScreenState extends State<NativeScreen> {
  String currentEndpoint = homeEndpoint;

  late Future<UiScreen> screen;

  @override
  void initState() {
    super.initState();

    screen = NativeApi.fetchScreen(currentEndpoint);
  }

  // ========================================
  // SCREEN LOADING
  // ========================================

  void loadScreen(String endpoint) {
    setState(() {
      currentEndpoint = endpoint;

      screen = NativeApi.fetchScreen(endpoint);
    });
  }

  void reload() {
    loadScreen(currentEndpoint);
  }

  // ========================================
  // SERVER-DRIVEN ACTIONS
  // ========================================

  void handleAction(UiAction action) {
    switch (action) {
      case UiAction.ACTION_RELOAD:
        reload();
        return;

      case UiAction.ACTION_HOME:
        loadScreen(homeEndpoint);
        return;

      case UiAction.ACTION_DETAILS:
        loadScreen(detailsEndpoint);
        return;

      default:
        debugPrint('Unsupported action: $action');
    }
  }

  // ========================================
  // LOADING STATE
  // ========================================

  Widget renderLoading() {
    return const Scaffold(
      backgroundColor: defaultBackground,
      body: Center(child: CircularProgressIndicator()),
    );
  }

  // ========================================
  // ERROR STATE
  // ========================================

  Widget renderError(Object? error) {
    return Scaffold(
      backgroundColor: defaultBackground,

      appBar: AppBar(
        title: const Text('Native Clojure'),
        backgroundColor: defaultPurple,
        foregroundColor: Colors.white,
      ),

      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(32),

          child: Column(
            mainAxisSize: MainAxisSize.min,

            children: [
              const Icon(Icons.cloud_off, size: 64, color: Colors.grey),

              const SizedBox(height: 24),

              const Text(
                'Unable to load native screen',
                style: TextStyle(fontSize: 24),
              ),

              const SizedBox(height: 12),

              SelectableText(error.toString(), textAlign: TextAlign.center),

              const SizedBox(height: 24),

              FilledButton.icon(
                onPressed: reload,
                icon: const Icon(Icons.refresh),
                label: const Text('Try again'),
              ),
            ],
          ),
        ),
      ),
    );
  }

  // ========================================
  // SERVER-DRIVEN UI
  // ========================================

  Widget renderScreen(UiScreen data) {
    final renderer = WidgetRenderer(onAction: handleAction);

    final background = renderer.color(data.backgroundArgb, defaultBackground);

    final appBarColor = renderer.color(data.appBarArgb, defaultPurple);

    final maxWidth = renderer.dimension(
      data.maxWidth,
      fallback: 880,
      maximum: 2400,
    );

    return Scaffold(
      backgroundColor: background,

      appBar: AppBar(
        title: Text(data.title),
        backgroundColor: appBarColor,
        foregroundColor: Colors.white,

        actions: [
          IconButton(
            tooltip: 'Reload screen',
            icon: const Icon(Icons.refresh),
            onPressed: reload,
          ),
        ],
      ),

      body: SafeArea(
        child: SingleChildScrollView(
          key: ValueKey(data.id),

          child: Center(
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: maxWidth),

              child: SizedBox(
                width: double.infinity,

                // Entire UI comes from Protobuf.
                child: renderer.render(data.root),
              ),
            ),
          ),
        ),
      ),
    );
  }

  // ========================================
  // MAIN BUILD
  // ========================================

  @override
  Widget build(BuildContext context) {
    return FutureBuilder<UiScreen>(
      future: screen,

      builder: (context, snapshot) {
        if (snapshot.connectionState == ConnectionState.waiting) {
          return renderLoading();
        }

        if (snapshot.hasError) {
          return renderError(snapshot.error);
        }

        if (!snapshot.hasData) {
          return renderError('Empty response');
        }

        return renderScreen(snapshot.data!);
      },
    );
  }
}
