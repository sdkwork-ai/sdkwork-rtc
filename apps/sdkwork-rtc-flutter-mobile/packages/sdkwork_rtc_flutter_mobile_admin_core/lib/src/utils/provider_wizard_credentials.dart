import '../models/provider_credential.dart';
import '../models/provider_schema.dart';

/// Resolves the canonical secret-store reference declared by a credential
/// role schema. The reference comes from the schema placeholder (never from
/// the raw secret value) and falls back to a provider/role-scoped path.
String providerCredentialRefForRole(
  String provider,
  CredentialRoleSchema role,
) {
  for (final field in role.fields) {
    if (field.key != 'credentialRef') {
      continue;
    }
    final placeholder = field.placeholder?.trim() ?? '';
    if (placeholder.isNotEmpty) {
      return placeholder;
    }
  }
  return 'secret://rtc/$provider/${role.role}';
}

/// Returns the credential role that backs participant media token issuance.
CredentialRoleSchema? primaryCredentialRole(ProviderConfigSchema schema) {
  for (final preferred in const ['usersig_signing', 'rtc_token_signing']) {
    for (final role in schema.credentialRoles) {
      if (role.role == preferred) {
        return role;
      }
    }
  }
  return schema.credentialRoles.isNotEmpty ? schema.credentialRoles.first : null;
}

/// Builds a provider credential command from wizard field values.
///
/// A role that is not required and has no entered values is skipped. A role
/// with any entered value must satisfy every required schema field before a
/// command is emitted.
ProviderCredentialCommand? buildProviderCredentialCommand({
  required String provider,
  required CredentialRoleSchema role,
  required Map<String, String> values,
  bool required = false,
}) {
  final normalized = <String, String>{
    for (final entry in values.entries) entry.key: entry.value.trim(),
  };
  final hasAnyValue = normalized.values.any((value) => value.isNotEmpty);
  if (!required && !hasAnyValue) {
    return null;
  }

  for (final field in role.fields) {
    if (!field.required) {
      continue;
    }
    final value = normalized[field.key] ?? '';
    if (value.isEmpty) {
      throw ArgumentError(
        '${field.label.trim().isEmpty ? field.key : field.label} is required for ${role.label.trim().isEmpty ? role.role : role.label}.',
      );
    }
  }

  ConfigFieldSchema? primaryField;
  ConfigFieldSchema? secondaryField;
  for (final field in role.fields) {
    if (field.key == 'credentialRef') {
      primaryField = field;
    } else if (field.key == 'credentialFingerprint') {
      secondaryField = field;
    }
  }
  if (primaryField == null && role.fields.isNotEmpty) {
    primaryField = role.fields.first;
  }

  final primaryKey = primaryField?.key ?? 'credentialRef';
  final secondaryKey = secondaryField?.key;
  final primarySecret = normalized[primaryKey] ?? '';
  final secondarySecret = secondaryKey == null ? '' : (normalized[secondaryKey] ?? '');

  return ProviderCredentialCommand(
    credentialRole: role.role,
    credentialKind: secondaryField != null ? 'access_key_pair' : 'secret_text',
    credentialLabel: role.label.trim().isEmpty ? role.role : role.label.trim(),
    credentialRef: providerCredentialRefForRole(provider, role),
    credentialSecret: primarySecret.isEmpty ? null : primarySecret,
    credentialFingerprint: secondarySecret.isEmpty ? null : secondarySecret,
  );
}

/// Maps provider schema capability declarations to the canonical backend
/// capability snapshot shape required by profile creation.
Map<String, dynamic> providerCapabilitiesFromSchema(
  ProviderConfigSchema schema,
  String? region,
) {
  final declared = <String>{
    ...schema.requiredCapabilities,
    ...schema.optionalCapabilities,
  };
  bool enabled(String capability) => declared.contains(capability);
  final normalizedRegion = region?.trim() ?? '';
  final liveBroadcast = enabled('live.broadcast');
  final liveAudience = enabled('live.audience');
  return <String, dynamic>{
    'audio': enabled('media.audio'),
    'video': enabled('media.video'),
    'live': liveBroadcast || liveAudience,
    'liveBroadcast': liveBroadcast,
    'liveAudience': liveAudience,
    'cdnRelay': enabled('cdn-relay'),
    'screenShare': enabled('screen-share'),
    'recording': enabled('recording'),
    'webhook': enabled('provider.webhook'),
    'activeQuery': enabled('provider.active-query'),
    'supportedRegions': normalizedRegion.isEmpty ? <String>[] : <String>[normalizedRegion],
    'providerFeatures': <String, dynamic>{},
  };
}
