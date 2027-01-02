import '../models/provider_account.dart';
import '../models/provider_application.dart';
import '../models/provider_credential.dart';
import '../models/provider_profile.dart';
import '../models/provider_route.dart';
import '../models/provider_wizard_result.dart';
import 'provider_account_service.dart';
import 'provider_application_service.dart';
import 'provider_credential_service.dart';
import 'provider_profile_service.dart';
import 'provider_route_service.dart';

typedef PersistProviderWizardServices = ({
  ProviderAccountService accounts,
  ProviderApplicationService applications,
  ProviderCredentialService credentials,
  ProviderProfileService profiles,
  ProviderRouteService routes,
});

Future<PersistProviderWizardResult> persistProviderWizard(
  PersistProviderWizardServices services,
  ProviderWizardResult result,
) async {
  final accountPage = await services.accounts.list(
    provider: result.account.provider,
    pageSize: 200,
  );
  ProviderAccount? existingAccount;
  for (final candidate in accountPage.items) {
    if (candidate.provider == result.account.provider && candidate.code == result.account.code) {
      existingAccount = candidate;
      break;
    }
  }
  final accountCommand = ProviderAccountCommand(
    provider: result.account.provider,
    code: result.account.code,
    name: result.account.name,
    status: 'active',
    environment: result.account.environment,
    externalTenantId: result.account.externalTenantId,
    cloudAccountId: result.account.cloudAccountId,
    projectId: result.account.projectId,
    resourceGroupId: result.account.resourceGroupId,
  );
  final account = existingAccount == null
      ? await services.accounts.create(accountCommand)
      : await services.accounts.update(existingAccount.id, accountCommand);
  if (account == null) {
    throw StateError('Failed to persist provider account');
  }

  final existingApplications = await services.applications.list(account.id);
  ProviderApplication? existingApplication;
  for (final candidate in existingApplications) {
    if (candidate.code == result.application.code) {
      existingApplication = candidate;
      break;
    }
  }
  final applicationCommand = ProviderApplicationCommand(
    code: result.application.code,
    name: result.application.name,
    status: 'active',
    environment: result.application.environment,
    region: result.application.region,
    providerApplicationId: result.application.providerApplicationId,
    providerApplicationIdKind: result.application.providerApplicationIdKind,
    accessEndpoint: result.application.accessEndpoint,
    apiEndpoint: result.application.apiEndpoint,
    apiHost: result.application.apiHost,
    apiVersion: result.application.apiVersion,
    webhookCallbackUrl: result.application.webhookCallbackUrl,
    configSnapshot: result.application.configSnapshot,
  );
  final application = existingApplication == null
      ? await services.applications.create(account.id, applicationCommand)
      : await services.applications.update(existingApplication.id, applicationCommand);
  if (application == null) {
    throw StateError('Failed to persist provider application');
  }

  final existingCredentials = await services.credentials.list(application.id);
  final credentials = <ProviderCredential>[];
  for (final command in result.credentials) {
    ProviderCredential? existingCredential;
    for (final candidate in existingCredentials) {
      if (candidate.credentialRole == command.credentialRole &&
          (candidate.credentialLabel == command.credentialLabel ||
              candidate.credentialRef == command.credentialRef)) {
        existingCredential = candidate;
        break;
      }
    }
    final credentialCommand = ProviderCredentialCommand(
      credentialRole: command.credentialRole,
      credentialLabel: existingCredential?.credentialLabel ?? command.credentialLabel,
      credentialRef: existingCredential?.credentialRef ?? command.credentialRef,
      credentialKind: existingCredential?.credentialKind ??
          command.credentialKind ??
          'secret_text',
      credentialSecret: command.credentialSecret,
      credentialFingerprint: command.credentialFingerprint,
      secretVersion: command.secretVersion,
      status: 'active',
      validFrom: command.validFrom,
      expiresAt: command.expiresAt,
      rotationDueAt: command.rotationDueAt,
    );
    final credential = existingCredential == null
        ? await services.credentials.create(application.id, credentialCommand)
        : await services.credentials.update(existingCredential.id, credentialCommand);
    if (credential == null) {
      throw StateError('Failed to persist provider credential');
    }
    credentials.add(credential);
  }

  ProviderCredential? primaryCredential;
  for (final credential in credentials) {
    if (credential.credentialRole == 'rtc_token_signing' ||
        credential.credentialRole == 'usersig_signing') {
      primaryCredential = credential;
      break;
    }
  }
  primaryCredential ??= credentials.isNotEmpty ? credentials.first : null;

  final existingProfiles = await services.profiles.list(
    provider: result.profile.provider,
    pageSize: 200,
  );
  ProviderProfile? existingProfile;
  for (final candidate in existingProfiles.items) {
    if (candidate.provider == result.profile.provider &&
        candidate.code == result.profile.code) {
      existingProfile = candidate;
      break;
    }
  }
  final profileCommand = ProviderProfileCommand(
    provider: result.profile.provider,
    code: result.profile.code,
    name: result.profile.name,
    status: 'active',
    isDefault: result.profile.isDefault,
    priority: result.profile.priority,
    environment: result.profile.environment,
    region: result.profile.region,
    providerApplicationId: application.id,
    providerAppId: application.providerApplicationId,
    endpoint: result.profile.endpoint,
    credentialRef: primaryCredential?.credentialRef ?? result.profile.credentialRef,
    webhookSecretRef: result.profile.webhookSecretRef,
    capabilities: result.profile.capabilities,
    configSnapshot: result.profile.configSnapshot,
  );
  final profile = existingProfile == null
      ? await services.profiles.create(profileCommand)
      : await services.profiles.update(existingProfile.id, profileCommand);
  if (profile == null) {
    throw StateError('Failed to persist provider profile');
  }

  final region = (profile.region ?? result.profile.region ?? '').trim();
  final existingRoutes = await services.routes.list(pageSize: 200);
  ProviderRoute? existingRoute;
  for (final candidate in existingRoutes.items) {
    if (candidate.providerProfileId == profile.id &&
        candidate.routeType == 'region' &&
        (candidate.region ?? '').trim() == region) {
      existingRoute = candidate;
      break;
    }
  }
  final routeCommand = ProviderRouteCommand(
    providerProfileId: profile.id,
    routeType: 'region',
    region: region.isEmpty ? null : region,
    priority: profile.isDefault ? 0 : profile.priority,
    status: 'active',
  );
  final route = existingRoute == null
      ? await services.routes.create(routeCommand)
      : await services.routes.update(existingRoute.id, routeCommand);
  if (route == null) {
    throw StateError('Failed to persist provider route');
  }

  return PersistProviderWizardResult(
    account: account,
    application: application,
    credentials: credentials,
    profile: profile,
  );
}
