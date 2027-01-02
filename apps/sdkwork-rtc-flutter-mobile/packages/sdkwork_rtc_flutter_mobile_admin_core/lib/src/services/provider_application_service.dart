import 'package:sdkwork_rtc_backend_sdk/sdkwork_rtc_backend_sdk.dart'
    as generated;

import '../admin_sdk_mapper.dart';
import '../backend_rtc_client.dart';
import '../models/provider_application.dart';
import '../utils/idempotency.dart';

class ProviderApplicationService {
  final SdkworkBackendClient _client;

  ProviderApplicationService(this._client);

  Future<List<ProviderApplication>> list(String accountId) async {
    final response =
        await _client.rtcProviderApplications.rtcProviderAccountsApplicationsList(
      accountId,
    );
    return backendResponseItems(response)
        .map(ProviderApplication.fromJson)
        .toList();
  }

  Future<ProviderApplication?> get(String id) async {
    final response = await _client.rtcProviderApplications.retrieve(id);
    return ProviderApplication.fromJson(
      backendResponseEntity(response, 'Provider application response missing item'),
    );
  }

  Future<ProviderApplication?> create(
    String accountId,
    ProviderApplicationCommand command,
  ) async {
    final response =
        await _client.rtcProviderApplications.rtcProviderAccountsApplicationsCreate(
      accountId,
      generated.RtcProviderApplicationCommand.fromJson(command.toJson()),
      newAdminIdempotencyKey('provider-application-create'),
    );
    return ProviderApplication.fromJson(
      backendResponseEntity(response, 'Provider application response missing item'),
    );
  }

  Future<ProviderApplication?> update(
    String id,
    ProviderApplicationCommand command,
  ) async {
    final response = await _client.rtcProviderApplications.update(
      id,
      newAdminIdempotencyKey('provider-application-update'),
      generated.RtcProviderApplicationCommand.fromJson(command.toJson()),
    );
    return ProviderApplication.fromJson(
      backendResponseEntity(response, 'Provider application response missing item'),
    );
  }

  Future<ProviderApplication?> disable(String id, {String? reason}) async {
    final response = await _client.rtcProviderApplications.disable(
      id,
      generated.RtcProviderApplicationDisableRequest(reason: reason),
      newAdminIdempotencyKey('provider-application-disable'),
    );
    return ProviderApplication.fromJson(
      backendResponseEntity(response, 'Provider application response missing item'),
    );
  }
}
