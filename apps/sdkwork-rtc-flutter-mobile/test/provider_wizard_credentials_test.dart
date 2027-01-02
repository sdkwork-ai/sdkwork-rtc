import 'package:flutter_test/flutter_test.dart';
import 'package:sdkwork_rtc_flutter_mobile_admin_core/sdkwork_rtc_flutter_mobile_admin_core.dart';

void main() {
  ProviderConfigSchema volcengineSchema() {
    return ProviderConfigSchema(
      provider: 'volcengine',
      displayName: 'Volcengine RTC',
      description: 'Volcengine RTC provider',
      accountFields: const [],
      applicationFields: const [],
      credentialRoles: [
        CredentialRoleSchema(
          role: 'rtc_token_signing',
          label: 'RTC Token Signing',
          description: 'Token issuing credential',
          fields: [
            ConfigFieldSchema(
              key: 'credentialRef',
              label: 'App Key',
              type: 'secret_ref',
              required: true,
              placeholder: 'secret://rtc/volcengine/app-key',
            ),
          ],
        ),
        CredentialRoleSchema(
          role: 'open_api_signing',
          label: 'OpenAPI Signing',
          description: 'Access key pair',
          fields: [
            ConfigFieldSchema(
              key: 'credentialRef',
              label: 'Access Key ID',
              type: 'secret_ref',
              required: true,
              placeholder: 'secret://rtc/volcengine/access-key-id',
            ),
            ConfigFieldSchema(
              key: 'credentialFingerprint',
              label: 'Secret Access Key',
              type: 'secret_ref',
              required: true,
              placeholder: 'secret://rtc/volcengine/secret-access-key',
            ),
          ],
        ),
        CredentialRoleSchema(
          role: 'webhook_signing',
          label: 'Webhook Signing',
          description: 'Webhook secret',
          fields: [
            ConfigFieldSchema(
              key: 'credentialRef',
              label: 'Webhook Secret',
              type: 'secret_ref',
              required: false,
              placeholder: 'secret://rtc/volcengine/webhook',
            ),
          ],
        ),
      ],
      profileFields: const [],
      optionalCapabilities: [
        'recording',
        'artifact',
        'screen-share',
        'cloud-mix',
        'provider.active-query',
      ],
      requiredCapabilities: [
        'session',
        'credential',
        'provider.webhook',
        'health',
        'media.audio',
        'media.video',
        'live.broadcast',
        'live.audience',
        'provider.event-normalization',
      ],
    );
  }

  test('extracts single-resource entities from the standard item envelope', () {
    final account = ProviderAccount.fromJson(
      backendResponseEntity(
        <String, dynamic>{
          'code': 0,
          'data': <String, dynamic>{
            'item': <String, dynamic>{
              'id': 'account-1',
              'tenantId': '100',
              'organizationId': '0',
              'provider': 'volcengine',
              'code': 'default',
              'name': 'Volcengine',
              'status': 'active',
              'environment': 'production',
              'version': '0',
            },
          },
        },
        'Provider account response missing item',
      ),
    );
    expect(account.id, 'account-1');
    expect(account.provider, 'volcengine');
  });

  test('builds paired credential command with canonical reference and kind', () {
    final schema = volcengineSchema();
    final role = schema.credentialRoles[1];
    final command = buildProviderCredentialCommand(
      provider: schema.provider,
      role: role,
      values: const {
        'credentialRef': 'ak-123',
        'credentialFingerprint': 'sk-secret',
      },
      required: false,
    );

    expect(command, isNotNull);
    expect(command!.credentialRole, 'open_api_signing');
    expect(command.credentialKind, 'access_key_pair');
    expect(command.credentialRef, 'secret://rtc/volcengine/access-key-id');
    expect(command.credentialSecret, 'ak-123');
    expect(command.credentialFingerprint, 'sk-secret');
    final json = command.toJson();
    expect(json['credentialKind'], 'access_key_pair');
    expect(json['credentialSecret'], 'ak-123');
    expect(json['credentialFingerprint'], 'sk-secret');
  });

  test('skips empty optional role and rejects incomplete required roles', () {
    final schema = volcengineSchema();
    final primary = schema.credentialRoles.first;
    final openApi = schema.credentialRoles[1];

    expect(
      buildProviderCredentialCommand(
        provider: schema.provider,
        role: openApi,
        values: const {},
        required: false,
      ),
      isNull,
    );
    expect(
      () => buildProviderCredentialCommand(
        provider: schema.provider,
        role: primary,
        values: const {'credentialRef': '   '},
        required: true,
      ),
      throwsArgumentError,
    );
    expect(
      () => buildProviderCredentialCommand(
        provider: schema.provider,
        role: openApi,
        values: const {'credentialRef': 'only-access-key'},
        required: false,
      ),
      throwsArgumentError,
    );
  });

  test('maps required capabilities and region to canonical profile snapshot', () {
    final schema = volcengineSchema();
    final capabilities = providerCapabilitiesFromSchema(schema, 'cn-beijing');
    expect(capabilities['audio'], isTrue);
    expect(capabilities['video'], isTrue);
    expect(capabilities['live'], isTrue);
    expect(capabilities['liveBroadcast'], isTrue);
    expect(capabilities['liveAudience'], isTrue);
    expect(capabilities['screenShare'], isTrue);
    expect(capabilities['recording'], isTrue);
    expect(capabilities['webhook'], isTrue);
    expect(capabilities['activeQuery'], isTrue);
    expect(capabilities['supportedRegions'], ['cn-beijing']);
    expect(capabilities['providerFeatures'], isEmpty);
  });

  test('encodes credential secrets and profile application linkage', () {
    final credential = ProviderCredentialCommand(
      credentialRole: 'rtc_token_signing',
      credentialKind: 'secret_text',
      credentialLabel: 'RTC Token Signing',
      credentialRef: 'secret://rtc/volcengine/app-key',
      credentialSecret: 'app-key-secret',
      status: 'active',
    );
    expect(credential.toJson()['credentialSecret'], 'app-key-secret');
    expect(credential.toJson()['credentialKind'], 'secret_text');

    final profile = ProviderProfileCommand(
      provider: 'volcengine',
      code: 'default',
      name: 'Volcengine',
      isDefault: true,
      priority: 100,
      environment: 'production',
      region: 'cn-beijing',
      providerApplicationId: 'application-1',
      providerAppId: 'volc-app-1',
      credentialRef: 'secret://rtc/volcengine/app-key',
      capabilities: providerCapabilitiesFromSchema(volcengineSchema(), 'cn-beijing'),
      configSnapshot: const {'region': 'cn-beijing'},
    );
    final json = profile.toJson();
    expect(json['providerApplicationId'], 'application-1');
    expect(json['providerAppId'], 'volc-app-1');
  });

  test('seeds schema defaults and validates numeric credential TTL bounds', () {
    final fields = [
      ConfigFieldSchema(
        key: 'apiVersion',
        label: 'API Version',
        type: 'string',
        defaultValue: '2023-11-01',
      ),
      ConfigFieldSchema(
        key: 'credentialTtlSeconds',
        label: 'Credential TTL',
        type: 'number',
        defaultValue: 3600,
        min: 300,
        max: 86400,
      ),
    ];
    final defaults = schemaDefaultValues(fields);
    expect(defaults['apiVersion'], '2023-11-01');
    expect(defaults['credentialTtlSeconds'], 3600);

    final ttlField = fields[1];
    expect(parseSchemaNumberField(ttlField, ''), isNull);
    expect(parseSchemaNumberField(ttlField, '  '), isNull);
    expect(parseSchemaNumberField(ttlField, 'not-a-number'), isNull);
    expect(parseSchemaNumberField(ttlField, '7200'), 7200);
    expect(parseSchemaNumberField(ttlField, '60'), 300);
    expect(parseSchemaNumberField(ttlField, '999999'), 86400);
  });
}
