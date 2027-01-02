import 'package:sdkwork_rtc_flutter_mobile_core/sdkwork_rtc_flutter_mobile_core.dart';

import 'rtc_command_idempotency.dart';

class ParticipantCredentialService {
  final SdkworkAppClient _client;

  ParticipantCredentialService(this._client);

  Future<String> issue(
    String mediaSessionId,
    String participantId, {
    String reason = 'join',
    String? idempotencyKey,
  }) async {
    final response = await _client.rtcParticipantCredentials
        .rtcMediaSessionsParticipantCredentialsIssue(
      mediaSessionId,
      participantId,
      {'reason': reason},
      idempotencyKey ??
          createRtcCommandIdempotencyKey('participant-credential-issue'),
    );
    return extractIssuedParticipantCredential(response);
  }
}

String extractIssuedParticipantCredential(dynamic response) {
  Map<String, dynamic>? envelope;
  if (response is Map<String, dynamic>) {
    envelope = response;
  } else if (response is Map) {
    envelope = Map<String, dynamic>.from(response);
  } else if (response != null) {
    final dynamic value = response;
    envelope = <String, dynamic>{
      'code': value.code ?? 0,
      'data': value.data,
    };
  }
  final entity = appSdkEnvelopeEntityFromMap(
    envelope,
    'RTC participant credential was not issued',
  );
  final credential = entity['credential'];
  if (credential is! String || credential.trim().isEmpty) {
    throw StateError('RTC participant credential was not issued');
  }
  return credential;
}
