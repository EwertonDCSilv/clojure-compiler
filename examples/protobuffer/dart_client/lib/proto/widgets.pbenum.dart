// This is a generated file - do not edit.
//
// Generated from widgets.proto.

// @dart = 3.3

// ignore_for_file: annotate_overrides, camel_case_types, comment_references
// ignore_for_file: constant_identifier_names
// ignore_for_file: curly_braces_in_flow_control_structures
// ignore_for_file: deprecated_member_use_from_same_package, library_prefixes
// ignore_for_file: non_constant_identifier_names, prefer_relative_imports

import 'dart:core' as $core;

import 'package:protobuf/protobuf.dart' as $pb;

class NodeKind extends $pb.ProtobufEnum {
  static const NodeKind NODE_UNSPECIFIED =
      NodeKind._(0, _omitEnumNames ? '' : 'NODE_UNSPECIFIED');
  static const NodeKind NODE_COLUMN =
      NodeKind._(1, _omitEnumNames ? '' : 'NODE_COLUMN');
  static const NodeKind NODE_ROW =
      NodeKind._(2, _omitEnumNames ? '' : 'NODE_ROW');
  static const NodeKind NODE_TEXT =
      NodeKind._(3, _omitEnumNames ? '' : 'NODE_TEXT');
  static const NodeKind NODE_CARD =
      NodeKind._(4, _omitEnumNames ? '' : 'NODE_CARD');
  static const NodeKind NODE_BUTTON =
      NodeKind._(5, _omitEnumNames ? '' : 'NODE_BUTTON');
  static const NodeKind NODE_SPACER =
      NodeKind._(6, _omitEnumNames ? '' : 'NODE_SPACER');
  static const NodeKind NODE_CENTER =
      NodeKind._(7, _omitEnumNames ? '' : 'NODE_CENTER');

  static const $core.List<NodeKind> values = <NodeKind>[
    NODE_UNSPECIFIED,
    NODE_COLUMN,
    NODE_ROW,
    NODE_TEXT,
    NODE_CARD,
    NODE_BUTTON,
    NODE_SPACER,
    NODE_CENTER,
  ];

  static final $core.List<NodeKind?> _byValue =
      $pb.ProtobufEnum.$_initByValueList(values, 7);
  static NodeKind? valueOf($core.int value) =>
      value < 0 || value >= _byValue.length ? null : _byValue[value];

  const NodeKind._(super.value, super.name);
}

class UiAction extends $pb.ProtobufEnum {
  static const UiAction ACTION_UNSPECIFIED =
      UiAction._(0, _omitEnumNames ? '' : 'ACTION_UNSPECIFIED');
  static const UiAction ACTION_RELOAD =
      UiAction._(1, _omitEnumNames ? '' : 'ACTION_RELOAD');
  static const UiAction ACTION_HOME =
      UiAction._(2, _omitEnumNames ? '' : 'ACTION_HOME');
  static const UiAction ACTION_DETAILS =
      UiAction._(3, _omitEnumNames ? '' : 'ACTION_DETAILS');

  static const $core.List<UiAction> values = <UiAction>[
    ACTION_UNSPECIFIED,
    ACTION_RELOAD,
    ACTION_HOME,
    ACTION_DETAILS,
  ];

  static final $core.List<UiAction?> _byValue =
      $pb.ProtobufEnum.$_initByValueList(values, 3);
  static UiAction? valueOf($core.int value) =>
      value < 0 || value >= _byValue.length ? null : _byValue[value];

  const UiAction._(super.value, super.name);
}

const $core.bool _omitEnumNames =
    $core.bool.fromEnvironment('protobuf.omit_enum_names');
