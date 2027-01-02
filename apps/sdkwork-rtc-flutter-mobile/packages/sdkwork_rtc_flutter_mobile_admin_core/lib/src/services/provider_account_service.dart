import 'package:sdkwork_rtc_backend_sdk/sdkwork_rtc_backend_sdk.dart'
    as generated;

import '../admin_sdk_mapper.dart';
import '../backend_rtc_client.dart';
import '../models/paginated_list_result.dart';
import '../models/provider_account.dart';
import '../utils/idempotency.dart';

class ProviderAccountService {
  final SdkworkBackendClient _client;

  ProviderAccountService(this._client);

  Future<PaginatedListResult<ProviderAccount>> list({
    String? provider,
    String? status,
    String? environment,
    int? page,
    int? pageSize,
    String? cursor,
    String? search,
    String? sort,
  }) async {
    final response = await _client.rtcProviderAccounts.list(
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
          .map(ProviderAccount.fromJson)
          .toList(),
      nextCursor: backendResponseNextCursor(response),
    );
  }

  Future<ProviderAccount?> get(String id) async {
    final response = await _client.rtcProviderAccounts.retrieve(id);
    return ProviderAccount.fromJson(
      backendResponseEntity(response, 'Provider account response missing item'),
    );
  }

  Future<ProviderAccount?> create(ProviderAccountCommand command) async {
    final response = await _client.rtcProviderAccounts.create(
      generated.RtcProviderAccountCommand.fromJson(command.toJson()),
      newAdminIdempotencyKey('provider-account-create'),
    );
    return ProviderAccount.fromJson(
      backendResponseEntity(response, 'Provider account response missing item'),
    );
  }

  Future<ProviderAccount?> update(String id, ProviderAccountCommand command) async {
    final response = await _client.rtcProviderAccounts.update(
      id,
      newAdminIdempotencyKey('provider-account-update'),
      generated.RtcProviderAccountCommand.fromJson(command.toJson()),
    );
    return ProviderAccount.fromJson(
      backendResponseEntity(response, 'Provider account response missing item'),
    );
  }

  Future<ProviderAccount?> disable(String id, {String? reason}) async {
    final response = await _client.rtcProviderAccounts.disable(
      id,
      generated.RtcProviderAccountDisableRequest(reason: reason),
      newAdminIdempotencyKey('provider-account-disable'),
    );
    return ProviderAccount.fromJson(
      backendResponseEntity(response, 'Provider account response missing item'),
    );
  }
}
