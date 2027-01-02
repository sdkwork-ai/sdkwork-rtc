import 'package:sdkwork_rtc_backend_sdk/sdkwork_rtc_backend_sdk.dart'
    as generated;

import '../admin_sdk_mapper.dart';
import '../backend_rtc_client.dart';
import '../models/paginated_list_result.dart';
import '../models/provider_profile.dart';
import '../utils/idempotency.dart';

class ProviderProfileService {
  final SdkworkBackendClient _client;

  ProviderProfileService(this._client);

  Future<PaginatedListResult<ProviderProfile>> list({
    String? provider,
    String? status,
    String? environment,
    int? page,
    int? pageSize,
    String? cursor,
    String? search,
    String? sort,
  }) async {
    final response = await _client.rtcProviderProfiles.list(
      page,
      pageSize,
      cursor,
      sort,
      search,
      provider,
      status,
      environment,
    );
    return PaginatedListResult(
      items: backendResponseItems(response)
          .map(ProviderProfile.fromJson)
          .toList(),
      nextCursor: backendResponseNextCursor(response),
    );
  }

  Future<ProviderProfile?> get(String id) async {
    final response = await _client.rtcProviderProfiles.retrieve(id);
    return ProviderProfile.fromJson(
      backendResponseEntity(response, 'Provider profile response missing item'),
    );
  }

  Future<ProviderProfile?> create(ProviderProfileCommand command) async {
    final response = await _client.rtcProviderProfiles.create(
      generated.RtcProviderProfileCommand.fromJson(command.toJson()),
      newAdminIdempotencyKey('provider-profile-create'),
    );
    return ProviderProfile.fromJson(
      backendResponseEntity(response, 'Provider profile response missing item'),
    );
  }

  Future<ProviderProfile?> update(
    String id,
    ProviderProfileCommand command,
  ) async {
    final response = await _client.rtcProviderProfiles.update(
      id,
      newAdminIdempotencyKey('provider-profile-update'),
      generated.RtcProviderProfileCommand.fromJson(command.toJson()),
    );
    return ProviderProfile.fromJson(
      backendResponseEntity(response, 'Provider profile response missing item'),
    );
  }

  Future<ProviderProfile?> disable(String id, {String? reason}) async {
    final response = await _client.rtcProviderProfiles.disable(
      id,
      generated.RtcProviderProfileDisableRequest(reason: reason),
      newAdminIdempotencyKey('provider-profile-disable'),
    );
    return ProviderProfile.fromJson(
      backendResponseEntity(response, 'Provider profile response missing item'),
    );
  }

  Future<Map<String, dynamic>?> verify(
    String id,
    String queryKind, {
    int? timeoutMs,
  }) async {
    final response = await _client.rtcProviderProfiles.verify(
      id,
      generated.RtcProviderProfileVerifyRequest(
        queryKind: queryKind,
        timeoutMs: timeoutMs,
      ),
      newAdminIdempotencyKey('provider-profile-verify'),
    );
    return backendResponseEntity(response, 'Provider profile verify response missing item');
  }

  Future<ProviderProfile?> configureCapabilities(
    String id,
    List<String> enabledCapabilities,
    List<String> disabledCapabilities,
  ) async {
    await _client.rtcProviderProfiles.capabilitiesUpdate(
      id,
      {
        'enabledCapabilities': enabledCapabilities,
        'disabledCapabilities': disabledCapabilities,
      },
      newAdminIdempotencyKey('provider-profile-capabilities'),
    );
    return get(id);
  }
}
