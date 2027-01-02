import 'package:sdkwork_rtc_flutter_mobile_core/sdkwork_rtc_flutter_mobile_core.dart';

import '../models/active_provider_profile.dart';

class ProviderProfileService {
  final SdkworkAppClient _client;

  ProviderProfileService(this._client);

  Future<List<RtcActiveProviderProfile>> listActive() async {
    final items = <RtcActiveProviderProfile>[];
    String? cursor;
    for (var pageIndex = 0; pageIndex < 50; pageIndex += 1) {
      final response = await _client.rtcProviderProfiles
          .activeList(null, 200, cursor, null, null);
      final page = appSdkEnvelopeListPageFromMap(
        <String, dynamic>{
          'code': response?.code ?? 0,
          'data': response?.data,
        },
        'RTC active provider profile list response missing items',
      );
      items.addAll(
        page.items.map(RtcActiveProviderProfile.fromJson).toList(),
      );
      final next = page.nextCursor?.trim();
      if (next == null || next.isEmpty) {
        break;
      }
      cursor = next;
    }
    return items;
  }

  bool _hasUsableProviderAppId(RtcActiveProviderProfile profile) {
    final normalized = profile.providerAppId?.trim().toLowerCase() ?? '';
    return normalized.isNotEmpty &&
        !normalized.startsWith('seed-') &&
        !normalized.startsWith('builtin-') &&
        !normalized.startsWith('mock-');
  }

  RtcActiveProviderProfile? resolveDefaultProfile(
    List<RtcActiveProviderProfile> profiles,
  ) {
    for (final profile in profiles) {
      if (profile.isDefault && _hasUsableProviderAppId(profile)) {
        return profile;
      }
    }
    for (final profile in profiles) {
      if (_hasUsableProviderAppId(profile)) {
        return profile;
      }
    }
    return null;
  }

  RtcActiveProviderProfile? resolveProfileForSession(
    List<RtcActiveProviderProfile> profiles,
    String? providerProfileId,
  ) {
    final normalizedProfileId = providerProfileId?.trim();
    if (normalizedProfileId != null && normalizedProfileId.isNotEmpty) {
      for (final profile in profiles) {
        if (profile.id == normalizedProfileId &&
            _hasUsableProviderAppId(profile)) {
          return profile;
        }
      }
      return null;
    }
    return resolveDefaultProfile(profiles);
  }

  String? resolveDefaultProviderAppId(List<RtcActiveProviderProfile> profiles) {
    return resolveDefaultProfile(profiles)?.providerAppId;
  }
}
