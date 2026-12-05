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

import 'widgets.pbenum.dart';

export 'package:protobuf/protobuf.dart' show GeneratedMessageGenericExtensions;

export 'widgets.pbenum.dart';

class UiNode extends $pb.GeneratedMessage {
  factory UiNode({
    NodeKind? kind,
    $core.String? text,
    $core.int? colorArgb,
    $core.int? backgroundArgb,
    $core.int? fontSize,
    $core.int? padding,
    $core.Iterable<UiNode>? children,
    UiAction? action,
    $core.int? spacing,
    $core.int? radius,
  }) {
    final result = UiNode._();
    if (kind != null) result.kind = kind;
    if (text != null) result.text = text;
    if (colorArgb != null) result.colorArgb = colorArgb;
    if (backgroundArgb != null) result.backgroundArgb = backgroundArgb;
    if (fontSize != null) result.fontSize = fontSize;
    if (padding != null) result.padding = padding;
    if (children != null) result.children.addAll(children);
    if (action != null) result.action = action;
    if (spacing != null) result.spacing = spacing;
    if (radius != null) result.radius = radius;
    return result;
  }

  UiNode._();

  factory UiNode.fromBuffer($core.List<$core.int> data,
          [$pb.ExtensionRegistry registry = $pb.ExtensionRegistry.EMPTY]) =>
      UiNode()..mergeFromBuffer(data, registry);
  factory UiNode.fromJson($core.String json,
          [$pb.ExtensionRegistry registry = $pb.ExtensionRegistry.EMPTY]) =>
      UiNode()..mergeFromJson(json, registry);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'UiNode',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'native_ui.v2'),
      createEmptyInstance: UiNode.$_createMessage)
    ..aE<NodeKind>(1, _omitFieldNames ? '' : 'kind',
        enumValues: NodeKind.values)
    ..aOS(2, _omitFieldNames ? '' : 'text')
    ..aI(3, _omitFieldNames ? '' : 'colorArgb', fieldType: $pb.PbFieldType.OU3)
    ..aI(4, _omitFieldNames ? '' : 'backgroundArgb',
        fieldType: $pb.PbFieldType.OU3)
    ..aI(5, _omitFieldNames ? '' : 'fontSize', fieldType: $pb.PbFieldType.OU3)
    ..aI(6, _omitFieldNames ? '' : 'padding', fieldType: $pb.PbFieldType.OU3)
    ..pPM<UiNode>(7, _omitFieldNames ? '' : 'children',
        subBuilder: UiNode.$_createMessage)
    ..aE<UiAction>(8, _omitFieldNames ? '' : 'action',
        enumValues: UiAction.values)
    ..aI(9, _omitFieldNames ? '' : 'spacing', fieldType: $pb.PbFieldType.OU3)
    ..aI(10, _omitFieldNames ? '' : 'radius', fieldType: $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('See https://github.com/google/protobuf.dart/issues/998.')
  UiNode clone() => deepCopy();
  @$core.Deprecated('See https://github.com/google/protobuf.dart/issues/998.')
  UiNode copyWith(void Function(UiNode) updates) =>
      super.copyWith((message) => updates(message as UiNode)) as UiNode;

  @$core.override
  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  @$core.Deprecated('Use UiNode() / UiNode.new instead')
  static UiNode create() => UiNode._();
  static $pb.GeneratedMessage $_createMessage() => UiNode._();
  @$core.override
  UiNode createEmptyInstance() => UiNode._();
  @$core.pragma('dart2js:noInline')
  static UiNode getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<UiNode>(UiNode.$_createMessage);
  static UiNode? _defaultInstance;

  @$pb.TagNumber(1)
  NodeKind get kind => $_getN(0);
  @$pb.TagNumber(1)
  set kind(NodeKind value) => $_setField(1, value);
  @$pb.TagNumber(1)
  $core.bool hasKind() => $_has(0);
  @$pb.TagNumber(1)
  void clearKind() => $_clearField(1);

  @$pb.TagNumber(2)
  $core.String get text => $_getSZ(1);
  @$pb.TagNumber(2)
  set text($core.String value) => $_setString(1, value);
  @$pb.TagNumber(2)
  $core.bool hasText() => $_has(1);
  @$pb.TagNumber(2)
  void clearText() => $_clearField(2);

  @$pb.TagNumber(3)
  $core.int get colorArgb => $_getIZ(2);
  @$pb.TagNumber(3)
  set colorArgb($core.int value) => $_setUnsignedInt32(2, value);
  @$pb.TagNumber(3)
  $core.bool hasColorArgb() => $_has(2);
  @$pb.TagNumber(3)
  void clearColorArgb() => $_clearField(3);

  @$pb.TagNumber(4)
  $core.int get backgroundArgb => $_getIZ(3);
  @$pb.TagNumber(4)
  set backgroundArgb($core.int value) => $_setUnsignedInt32(3, value);
  @$pb.TagNumber(4)
  $core.bool hasBackgroundArgb() => $_has(3);
  @$pb.TagNumber(4)
  void clearBackgroundArgb() => $_clearField(4);

  @$pb.TagNumber(5)
  $core.int get fontSize => $_getIZ(4);
  @$pb.TagNumber(5)
  set fontSize($core.int value) => $_setUnsignedInt32(4, value);
  @$pb.TagNumber(5)
  $core.bool hasFontSize() => $_has(4);
  @$pb.TagNumber(5)
  void clearFontSize() => $_clearField(5);

  @$pb.TagNumber(6)
  $core.int get padding => $_getIZ(5);
  @$pb.TagNumber(6)
  set padding($core.int value) => $_setUnsignedInt32(5, value);
  @$pb.TagNumber(6)
  $core.bool hasPadding() => $_has(5);
  @$pb.TagNumber(6)
  void clearPadding() => $_clearField(6);

  @$pb.TagNumber(7)
  $pb.PbList<UiNode> get children => $_getList(6);

  @$pb.TagNumber(8)
  UiAction get action => $_getN(7);
  @$pb.TagNumber(8)
  set action(UiAction value) => $_setField(8, value);
  @$pb.TagNumber(8)
  $core.bool hasAction() => $_has(7);
  @$pb.TagNumber(8)
  void clearAction() => $_clearField(8);

  @$pb.TagNumber(9)
  $core.int get spacing => $_getIZ(8);
  @$pb.TagNumber(9)
  set spacing($core.int value) => $_setUnsignedInt32(8, value);
  @$pb.TagNumber(9)
  $core.bool hasSpacing() => $_has(8);
  @$pb.TagNumber(9)
  void clearSpacing() => $_clearField(9);

  @$pb.TagNumber(10)
  $core.int get radius => $_getIZ(9);
  @$pb.TagNumber(10)
  set radius($core.int value) => $_setUnsignedInt32(9, value);
  @$pb.TagNumber(10)
  $core.bool hasRadius() => $_has(9);
  @$pb.TagNumber(10)
  void clearRadius() => $_clearField(10);
}

class UiScreen extends $pb.GeneratedMessage {
  factory UiScreen({
    $core.String? id,
    $core.int? version,
    $core.String? title,
    UiNode? root,
    $core.int? backgroundArgb,
    $core.int? appBarArgb,
    $core.int? maxWidth,
  }) {
    final result = UiScreen._();
    if (id != null) result.id = id;
    if (version != null) result.version = version;
    if (title != null) result.title = title;
    if (root != null) result.root = root;
    if (backgroundArgb != null) result.backgroundArgb = backgroundArgb;
    if (appBarArgb != null) result.appBarArgb = appBarArgb;
    if (maxWidth != null) result.maxWidth = maxWidth;
    return result;
  }

  UiScreen._();

  factory UiScreen.fromBuffer($core.List<$core.int> data,
          [$pb.ExtensionRegistry registry = $pb.ExtensionRegistry.EMPTY]) =>
      UiScreen()..mergeFromBuffer(data, registry);
  factory UiScreen.fromJson($core.String json,
          [$pb.ExtensionRegistry registry = $pb.ExtensionRegistry.EMPTY]) =>
      UiScreen()..mergeFromJson(json, registry);

  static final $pb.BuilderInfo _i = $pb.BuilderInfo(
      _omitMessageNames ? '' : 'UiScreen',
      package: const $pb.PackageName(_omitMessageNames ? '' : 'native_ui.v2'),
      createEmptyInstance: UiScreen.$_createMessage)
    ..aOS(1, _omitFieldNames ? '' : 'id')
    ..aI(2, _omitFieldNames ? '' : 'version', fieldType: $pb.PbFieldType.OU3)
    ..aOS(3, _omitFieldNames ? '' : 'title')
    ..aOM<UiNode>(4, _omitFieldNames ? '' : 'root',
        subBuilder: UiNode.$_createMessage)
    ..aI(5, _omitFieldNames ? '' : 'backgroundArgb',
        fieldType: $pb.PbFieldType.OU3)
    ..aI(6, _omitFieldNames ? '' : 'appBarArgb', fieldType: $pb.PbFieldType.OU3)
    ..aI(7, _omitFieldNames ? '' : 'maxWidth', fieldType: $pb.PbFieldType.OU3)
    ..hasRequiredFields = false;

  @$core.Deprecated('See https://github.com/google/protobuf.dart/issues/998.')
  UiScreen clone() => deepCopy();
  @$core.Deprecated('See https://github.com/google/protobuf.dart/issues/998.')
  UiScreen copyWith(void Function(UiScreen) updates) =>
      super.copyWith((message) => updates(message as UiScreen)) as UiScreen;

  @$core.override
  $pb.BuilderInfo get info_ => _i;

  @$core.pragma('dart2js:noInline')
  @$core.Deprecated('Use UiScreen() / UiScreen.new instead')
  static UiScreen create() => UiScreen._();
  static $pb.GeneratedMessage $_createMessage() => UiScreen._();
  @$core.override
  UiScreen createEmptyInstance() => UiScreen._();
  @$core.pragma('dart2js:noInline')
  static UiScreen getDefault() => _defaultInstance ??=
      $pb.GeneratedMessage.$_defaultFor<UiScreen>(UiScreen.$_createMessage);
  static UiScreen? _defaultInstance;

  @$pb.TagNumber(1)
  $core.String get id => $_getSZ(0);
  @$pb.TagNumber(1)
  set id($core.String value) => $_setString(0, value);
  @$pb.TagNumber(1)
  $core.bool hasId() => $_has(0);
  @$pb.TagNumber(1)
  void clearId() => $_clearField(1);

  @$pb.TagNumber(2)
  $core.int get version => $_getIZ(1);
  @$pb.TagNumber(2)
  set version($core.int value) => $_setUnsignedInt32(1, value);
  @$pb.TagNumber(2)
  $core.bool hasVersion() => $_has(1);
  @$pb.TagNumber(2)
  void clearVersion() => $_clearField(2);

  @$pb.TagNumber(3)
  $core.String get title => $_getSZ(2);
  @$pb.TagNumber(3)
  set title($core.String value) => $_setString(2, value);
  @$pb.TagNumber(3)
  $core.bool hasTitle() => $_has(2);
  @$pb.TagNumber(3)
  void clearTitle() => $_clearField(3);

  @$pb.TagNumber(4)
  UiNode get root => $_getN(3);
  @$pb.TagNumber(4)
  set root(UiNode value) => $_setField(4, value);
  @$pb.TagNumber(4)
  $core.bool hasRoot() => $_has(3);
  @$pb.TagNumber(4)
  void clearRoot() => $_clearField(4);
  @$pb.TagNumber(4)
  UiNode ensureRoot() => $_ensure(3);

  @$pb.TagNumber(5)
  $core.int get backgroundArgb => $_getIZ(4);
  @$pb.TagNumber(5)
  set backgroundArgb($core.int value) => $_setUnsignedInt32(4, value);
  @$pb.TagNumber(5)
  $core.bool hasBackgroundArgb() => $_has(4);
  @$pb.TagNumber(5)
  void clearBackgroundArgb() => $_clearField(5);

  @$pb.TagNumber(6)
  $core.int get appBarArgb => $_getIZ(5);
  @$pb.TagNumber(6)
  set appBarArgb($core.int value) => $_setUnsignedInt32(5, value);
  @$pb.TagNumber(6)
  $core.bool hasAppBarArgb() => $_has(5);
  @$pb.TagNumber(6)
  void clearAppBarArgb() => $_clearField(6);

  @$pb.TagNumber(7)
  $core.int get maxWidth => $_getIZ(6);
  @$pb.TagNumber(7)
  set maxWidth($core.int value) => $_setUnsignedInt32(6, value);
  @$pb.TagNumber(7)
  $core.bool hasMaxWidth() => $_has(6);
  @$pb.TagNumber(7)
  void clearMaxWidth() => $_clearField(7);
}

const $core.bool _omitFieldNames =
    $core.bool.fromEnvironment('protobuf.omit_field_names');
const $core.bool _omitMessageNames =
    $core.bool.fromEnvironment('protobuf.omit_message_names');
