import 'package:sdkwork_rtc_backend_sdk/sdkwork_rtc_backend_sdk.dart'
    as generated;

import '../admin_sdk_mapper.dart';
import '../backend_rtc_client.dart';
import '../models/paginated_list_result.dart';
import '../models/provider_route.dart';
import '../utils/idempotency.dart';

class ProviderRouteService {
  final SdkworkBackendClient _client;

  ProviderRouteService(this._client);

  Future<PaginatedListResult<ProviderRoute>> list({
    int? page,
    int? pageSize,
    String? cursor,
    String? search,
    String? sort,
  }) async {
    final response = await _client.rtcProviderRoutes.list(
      page,
      pageSize,
      cursor,
      sort,
      search,
    );
    return PaginatedListResult(
      items: backendResponseItems(response).map(ProviderRoute.fromJson).toList(),
      nextCursor: backendResponseNextCursor(response),
    );
  }

  Future<ProviderRoute?> create(ProviderRouteCommand command) async {
    final response = await _client.rtcProviderRoutes.create(
      generated.RtcProviderRouteCommand.fromJson(command.toJson()),
      newAdminIdempotencyKey('provider-route-create'),
    );
    return ProviderRoute.fromJson(
      backendResponseEntity(response, 'Provider route response missing item'),
    );
  }

  Future<ProviderRoute?> get(String id) async {
    final response = await _client.rtcProviderRoutes.retrieve(id);
    return ProviderRoute.fromJson(
      backendResponseEntity(response, 'Provider route response missing item'),
    );
  }

  Future<ProviderRoute?> update(String id, ProviderRouteCommand command) async {
    final response = await _client.rtcProviderRoutes.update(
      id,
      newAdminIdempotencyKey('provider-route-update'),
      generated.RtcProviderRouteCommand.fromJson(command.toJson()),
    );
    return ProviderRoute.fromJson(
      backendResponseEntity(response, 'Provider route response missing item'),
    );
  }

  Future<ProviderRoute?> disable(String id, {String? reason}) async {
    final response = await _client.rtcProviderRoutes.disable(
      id,
      generated.RtcProviderRouteDisableRequest(reason: reason),
      newAdminIdempotencyKey('provider-route-disable'),
    );
    return ProviderRoute.fromJson(
      backendResponseEntity(response, 'Provider route response missing item'),
    );
  }
}
