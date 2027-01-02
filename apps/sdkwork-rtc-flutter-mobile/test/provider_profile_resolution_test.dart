import 'package:flutter_test/flutter_test.dart';
import 'package:sdkwork_rtc_flutter_mobile_core/sdkwork_rtc_flutter_mobile_core.dart';
import 'package:sdkwork_rtc_flutter_mobile_rtc/sdkwork_rtc_flutter_mobile_rtc.dart';

void main() {
  test(
      'resolves the provider profile bound to the media session instead of the default',
      () {
    final client =
        createRtcAppClient(apiBaseUrl: 'http://127.0.0.1:18088').appSdk;
    final service = ProviderProfileService(client);
    final profiles = [
      const RtcActiveProviderProfile(
        id: 'profile-default',
        provider: 'volcengine',
        code: 'default',
        name: 'Volcengine',
        isDefault: true,
        priority: 0,
        environment: 'production',
        providerAppId: 'volc-app',
        healthStatus: 'healthy',
      ),
      const RtcActiveProviderProfile(
        id: 'profile-tencent',
        provider: 'tencent',
        code: 'default',
        name: 'Tencent',
        isDefault: false,
        priority: 100,
        environment: 'production',
        providerAppId: '1400000000',
        healthStatus: 'healthy',
      ),
    ];

    expect(
        service.resolveProfileForSession(profiles, 'profile-tencent')?.provider,
        'tencent');
    expect(
        service.resolveProfileForSession(profiles, 'missing-profile'), isNull);
    expect(service.resolveProfileForSession(profiles, null)?.id,
        'profile-default');
  });

  test('skips seeded placeholder provider app ids when resolving profiles', () {
    final client =
        createRtcAppClient(apiBaseUrl: 'http://127.0.0.1:18088').appSdk;
    final service = ProviderProfileService(client);
    final profiles = [
      const RtcActiveProviderProfile(
        id: 'profile-placeholder',
        provider: 'volcengine',
        code: 'default',
        name: 'Volcengine',
        isDefault: true,
        priority: 0,
        environment: 'production',
        providerAppId: 'builtin-volcengine-app-id',
        healthStatus: 'degraded',
      ),
      const RtcActiveProviderProfile(
        id: 'profile-configured',
        provider: 'volcengine',
        code: 'production',
        name: 'Volcengine Production',
        isDefault: false,
        priority: 100,
        environment: 'production',
        providerAppId: 'volc-app-real',
        healthStatus: 'healthy',
      ),
    ];

    expect(service.resolveDefaultProfile(profiles)?.id, 'profile-configured');
    expect(
      service.resolveProfileForSession(profiles, 'profile-placeholder'),
      isNull,
    );
  });

  test('creates media session payload with backend-required defaults', () {
    final payload = buildGeneratedRtcCreateMediaSessionRequest(
      const RtcCreateMediaSessionRequest(
        roomId: 'room-1',
        mediaMode: 'video',
      ),
    ).toJson();

    expect(payload['roomId'], 'room-1');
    expect(payload['mediaMode'], 'video');
    expect(payload['recordingRequested'], isFalse);
    expect(payload['metadata'], isA<Map<String, dynamic>>());
  });

  test('extracts participant credential from the standard API item envelope',
      () {
    final credential = extractIssuedParticipantCredential(
      <String, dynamic>{
        'code': 0,
        'data': <String, dynamic>{
          'item': <String, dynamic>{
            'credential': 'participant-token-1',
            'participantId': 'participant-1',
          },
        },
      },
    );
    expect(credential, 'participant-token-1');
  });

  test(
      'rejects providers without a bundled Flutter media runtime before touching native SDKs',
      () async {
    final runtime = SdkRtcMediaRuntime();
    final status = await runtime.join(
      const RtcMediaRuntimeJoinInput(
        appId: '1400000000',
        sessionId: 'session-1',
        roomId: 'room-1',
        participantId: 'participant-1',
        token: 'token-1',
        displayName: 'Tester',
        providerKey: 'tencent',
      ),
    );

    expect(status.connected, isFalse);
    expect(status.providerKey, 'tencent');
    expect(status.message,
        contains('does not have a bundled Flutter media runtime'));
  });
}
