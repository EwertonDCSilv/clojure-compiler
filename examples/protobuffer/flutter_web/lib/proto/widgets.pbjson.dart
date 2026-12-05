// This is a generated file - do not edit.
//
// Generated from widgets.proto.

// @dart = 3.3

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names
// ignore_for_file: curly_braces_in_flow_control_structures
// ignore_for_file: deprecated_member_use_from_same_package, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_relative_imports
// ignore_for_file: unused_import

import 'dart:convert' as $convert;
import 'dart:core' as $core;
import 'dart:typed_data' as $typed_data;

@$core.Deprecated('Use nodeKindDescriptor instead')
const NodeKind$json = {
  '1': 'NodeKind',
  '2': [
    {'1': 'NODE_UNSPECIFIED', '2': 0},
    {'1': 'NODE_COLUMN', '2': 1},
    {'1': 'NODE_ROW', '2': 2},
    {'1': 'NODE_TEXT', '2': 3},
    {'1': 'NODE_CARD', '2': 4},
    {'1': 'NODE_BUTTON', '2': 5},
    {'1': 'NODE_SPACER', '2': 6},
    {'1': 'NODE_CENTER', '2': 7},
  ],
};

/// Descriptor for `NodeKind`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List nodeKindDescriptor = $convert.base64Decode(
    'CghOb2RlS2luZBIUChBOT0RFX1VOU1BFQ0lGSUVEEAASDwoLTk9ERV9DT0xVTU4QARIMCghOT0'
    'RFX1JPVxACEg0KCU5PREVfVEVYVBADEg0KCU5PREVfQ0FSRBAEEg8KC05PREVfQlVUVE9OEAUS'
    'DwoLTk9ERV9TUEFDRVIQBhIPCgtOT0RFX0NFTlRFUhAH');

@$core.Deprecated('Use uiActionDescriptor instead')
const UiAction$json = {
  '1': 'UiAction',
  '2': [
    {'1': 'ACTION_UNSPECIFIED', '2': 0},
    {'1': 'ACTION_RELOAD', '2': 1},
    {'1': 'ACTION_HOME', '2': 2},
    {'1': 'ACTION_DETAILS', '2': 3},
  ],
};

/// Descriptor for `UiAction`. Decode as a `google.protobuf.EnumDescriptorProto`.
final $typed_data.Uint8List uiActionDescriptor = $convert.base64Decode(
    'CghVaUFjdGlvbhIWChJBQ1RJT05fVU5TUEVDSUZJRUQQABIRCg1BQ1RJT05fUkVMT0FEEAESDw'
    'oLQUNUSU9OX0hPTUUQAhISCg5BQ1RJT05fREVUQUlMUxAD');

@$core.Deprecated('Use uiNodeDescriptor instead')
const UiNode$json = {
  '1': 'UiNode',
  '2': [
    {
      '1': 'kind',
      '3': 1,
      '4': 1,
      '5': 14,
      '6': '.native_ui.v2.NodeKind',
      '10': 'kind'
    },
    {'1': 'text', '3': 2, '4': 1, '5': 9, '10': 'text'},
    {'1': 'color_argb', '3': 3, '4': 1, '5': 13, '10': 'colorArgb'},
    {'1': 'background_argb', '3': 4, '4': 1, '5': 13, '10': 'backgroundArgb'},
    {'1': 'font_size', '3': 5, '4': 1, '5': 13, '10': 'fontSize'},
    {'1': 'padding', '3': 6, '4': 1, '5': 13, '10': 'padding'},
    {
      '1': 'children',
      '3': 7,
      '4': 3,
      '5': 11,
      '6': '.native_ui.v2.UiNode',
      '10': 'children'
    },
    {
      '1': 'action',
      '3': 8,
      '4': 1,
      '5': 14,
      '6': '.native_ui.v2.UiAction',
      '10': 'action'
    },
    {'1': 'spacing', '3': 9, '4': 1, '5': 13, '10': 'spacing'},
    {'1': 'radius', '3': 10, '4': 1, '5': 13, '10': 'radius'},
  ],
};

/// Descriptor for `UiNode`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List uiNodeDescriptor = $convert.base64Decode(
    'CgZVaU5vZGUSKgoEa2luZBgBIAEoDjIWLm5hdGl2ZV91aS52Mi5Ob2RlS2luZFIEa2luZBISCg'
    'R0ZXh0GAIgASgJUgR0ZXh0Eh0KCmNvbG9yX2FyZ2IYAyABKA1SCWNvbG9yQXJnYhInCg9iYWNr'
    'Z3JvdW5kX2FyZ2IYBCABKA1SDmJhY2tncm91bmRBcmdiEhsKCWZvbnRfc2l6ZRgFIAEoDVIIZm'
    '9udFNpemUSGAoHcGFkZGluZxgGIAEoDVIHcGFkZGluZxIwCghjaGlsZHJlbhgHIAMoCzIULm5h'
    'dGl2ZV91aS52Mi5VaU5vZGVSCGNoaWxkcmVuEi4KBmFjdGlvbhgIIAEoDjIWLm5hdGl2ZV91aS'
    '52Mi5VaUFjdGlvblIGYWN0aW9uEhgKB3NwYWNpbmcYCSABKA1SB3NwYWNpbmcSFgoGcmFkaXVz'
    'GAogASgNUgZyYWRpdXM=');

@$core.Deprecated('Use uiScreenDescriptor instead')
const UiScreen$json = {
  '1': 'UiScreen',
  '2': [
    {'1': 'id', '3': 1, '4': 1, '5': 9, '10': 'id'},
    {'1': 'version', '3': 2, '4': 1, '5': 13, '10': 'version'},
    {'1': 'title', '3': 3, '4': 1, '5': 9, '10': 'title'},
    {
      '1': 'root',
      '3': 4,
      '4': 1,
      '5': 11,
      '6': '.native_ui.v2.UiNode',
      '10': 'root'
    },
    {'1': 'background_argb', '3': 5, '4': 1, '5': 13, '10': 'backgroundArgb'},
    {'1': 'app_bar_argb', '3': 6, '4': 1, '5': 13, '10': 'appBarArgb'},
    {'1': 'max_width', '3': 7, '4': 1, '5': 13, '10': 'maxWidth'},
  ],
};

/// Descriptor for `UiScreen`. Decode as a `google.protobuf.DescriptorProto`.
final $typed_data.Uint8List uiScreenDescriptor = $convert.base64Decode(
    'CghVaVNjcmVlbhIOCgJpZBgBIAEoCVICaWQSGAoHdmVyc2lvbhgCIAEoDVIHdmVyc2lvbhIUCg'
    'V0aXRsZRgDIAEoCVIFdGl0bGUSKAoEcm9vdBgEIAEoCzIULm5hdGl2ZV91aS52Mi5VaU5vZGVS'
    'BHJvb3QSJwoPYmFja2dyb3VuZF9hcmdiGAUgASgNUg5iYWNrZ3JvdW5kQXJnYhIgCgxhcHBfYm'
    'FyX2FyZ2IYBiABKA1SCmFwcEJhckFyZ2ISGwoJbWF4X3dpZHRoGAcgASgNUghtYXhXaWR0aA==');
