// Command-line client for the Protobuf server-driven UI example.
//
// Fetches the v2 screens served by examples/protobuffer/server.clj, validates
// them like the Flutter client does (status, content type, size, schema
// version, root widget) and prints each widget tree. Works against the native
// (18081) or the JVM (18082) server.
//
// Usage: dart run bin/screen_client.dart [base-url]
// The base URL defaults to $API_URL, then http://127.0.0.1:18081.
import 'dart:io';

import 'package:http/http.dart' as http;
import 'package:dart_client/proto/widgets.pb.dart';

const defaultBaseUrl = 'http://127.0.0.1:18081';
const endpoints = ['/v2/screen', '/v2/screen/details'];
const maxPayloadSize = 1024 * 1024;
const supportedVersion = 2;

/// Fetches one screen and returns its decoded message.
///
/// Throws [FormatException] when the response violates the v2 contract.
Future<UiScreen> fetchScreen(String baseUrl, String endpoint) async {
  final response = await http
      .get(
        Uri.parse('$baseUrl$endpoint'),
        headers: {'Accept': 'application/x-protobuf'},
      )
      .timeout(const Duration(seconds: 10));
  if (response.statusCode != 200) {
    throw FormatException('$endpoint: HTTP ${response.statusCode}');
  }
  final contentType = response.headers['content-type'] ?? '';
  if (!contentType.contains('application/x-protobuf')) {
    throw FormatException('$endpoint: invalid content type "$contentType"');
  }
  if (response.bodyBytes.length > maxPayloadSize) {
    throw FormatException('$endpoint: payload exceeds $maxPayloadSize bytes');
  }
  return validateScreen(endpoint, UiScreen.fromBuffer(response.bodyBytes));
}

/// Returns [screen] when it uses the supported version and has a root widget.
UiScreen validateScreen(String endpoint, UiScreen screen) {
  if (screen.version != supportedVersion) {
    throw FormatException('$endpoint: unsupported UI version ${screen.version}');
  }
  if (!screen.hasRoot()) {
    throw FormatException('$endpoint: screen has no root widget');
  }
  return screen;
}

/// Writes one line per widget, indented by depth.
void printNode(UiNode node, int depth) {
  final label = node.hasText() ? ' "${node.text}"' : '';
  final action =
      node.action == UiAction.ACTION_UNSPECIFIED ? '' : ' -> ${node.action.name}';
  stdout.writeln('${'  ' * depth}${node.kind.name}$label$action');
  for (final child in node.children) {
    printNode(child, depth + 1);
  }
}

Future<void> main(List<String> args) async {
  final baseUrl = args.isNotEmpty
      ? args.first
      : Platform.environment['API_URL'] ?? defaultBaseUrl;
  try {
    for (final endpoint in endpoints) {
      final screen = await fetchScreen(baseUrl, endpoint);
      stdout.writeln('$endpoint: id=${screen.id} version=${screen.version} '
          'title="${screen.title}" bytes=${screen.writeToBuffer().length}');
      printNode(screen.root, 1);
    }
  } on Exception catch (error) {
    stderr.writeln('screen_client: $error');
    exitCode = 1;
  }
}
