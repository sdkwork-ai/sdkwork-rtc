import type { RtcAdminCenterServices } from "../types/adminServices";
import type { ProviderWizardResult } from "../components/ProviderConfigWizard";
import type { ProviderAccount } from "../types/providerAccount";
import type { ProviderApplication } from "../types/providerApplication";
import type { ProviderCredential } from "../types/providerCredential";
import type { ProviderProfile } from "../types/providerProfile";
import type { ProviderRoute } from "../types/providerRoute";

export type PersistProviderWizardServices = Pick<
  RtcAdminCenterServices,
  "accounts" | "applications" | "credentials" | "profiles" | "routes"
>;

export interface PersistProviderWizardResult {
  account: ProviderAccount;
  application: ProviderApplication;
  credentials: ProviderCredential[];
  profile: ProviderProfile;
  route: ProviderRoute;
}

function isPlaceholderAppId(value: string | null | undefined): boolean {
  const normalized = value?.trim().toLowerCase() ?? "";
  return (
    normalized.length === 0 ||
    normalized.startsWith("seed-") ||
    normalized.startsWith("builtin-")
  );
}

/**
 * Persists a completed provider wizard as an idempotent bundle upsert.
 *
 * Re-running the wizard for an already-seeded provider updates its account,
 * application (App ID), credentials (sealed secrets), profile (active/default
 * binding) and region route instead of colliding with the seeded default rows.
 * The resulting bundle is immediately selectable by media sessions and by the
 * RTC test-call runtime.
 */
export async function persistProviderWizard(
  services: PersistProviderWizardServices,
  result: ProviderWizardResult,
): Promise<PersistProviderWizardResult> {
  const accountList = await services.accounts.list({ limit: 200 });
  const existingAccount =
    accountList.items.find(
      (account) =>
        account.provider === result.account.provider && account.code === result.account.code,
    ) ?? null;
  const account = existingAccount
    ? await services.accounts.update(existingAccount.id, {
        ...result.account,
        status: "active",
      })
    : await services.accounts.create({ ...result.account, status: "active" });

  const applicationList = await services.applications.list(account.id, { limit: 200 });
  const existingApplication =
    applicationList.items.find(
      (application) => application.code === result.application.code,
    ) ?? null;
  const application = existingApplication
    ? await services.applications.update(existingApplication.id, {
        ...result.application,
        status: "active",
      })
    : await services.applications.create(account.id, {
        ...result.application,
        status: "active",
      });

  const existingCredentials = (
    await services.credentials.list(application.id, { limit: 200 })
  ).items;
  const credentials: ProviderCredential[] = [];
  for (const command of result.credentials) {
    const existing =
      existingCredentials.find(
        (credential) =>
          credential.credentialRole === command.credentialRole &&
          (credential.credentialLabel === command.credentialLabel ||
            credential.credentialRef === command.credentialRef),
      ) ??
      existingCredentials.find(
        (credential) => credential.credentialRole === command.credentialRole,
      ) ??
      null;
    const payload = {
      ...command,
      credentialKind: existing?.credentialKind ?? command.credentialKind ?? "secret_text",
      credentialLabel: existing?.credentialLabel ?? command.credentialLabel,
      credentialRef: existing?.credentialRef ?? command.credentialRef,
      status: "active" as const,
    };
    if (existing) {
      credentials.push(await services.credentials.update(existing.id, payload));
    } else {
      credentials.push(await services.credentials.create(application.id, payload));
    }
  }

  const primaryCommand =
    result.credentials.find((command) => command.credentialRole === "rtc_token_signing") ??
    result.credentials.find((command) => command.credentialRole === "usersig_signing") ??
    result.credentials[0];
  const primaryCredential =
    credentials.find(
      (credential) => credential.credentialRole === primaryCommand?.credentialRole,
    ) ?? credentials[0];

  const profileList = await services.profiles.list({ limit: 200 });
  const existingProfile =
    profileList.items.find(
      (profile) =>
        profile.provider === result.profile.provider && profile.code === result.profile.code,
    ) ?? null;
  const providerAppId =
    result.profile.providerAppId &&
    !isPlaceholderAppId(result.profile.providerAppId)
      ? result.profile.providerAppId
      : application.providerApplicationId;
  const profileCommand = {
    ...result.profile,
    status: "active" as const,
    providerApplicationId: application.id,
    providerAppId,
    credentialRef: primaryCredential?.credentialRef ?? result.profile.credentialRef,
  };
  const profile = existingProfile
    ? await services.profiles.update(existingProfile.id, profileCommand)
    : await services.profiles.create(profileCommand);

  const region = (
    profile.region ??
    application.region ??
    result.profile.region ??
    ""
  ).trim();
  const routeList = await services.routes.list({ limit: 200 });
  const existingRoute =
    routeList.items.find(
      (route) =>
        route.providerProfileId === profile.id &&
        route.routeType === "region" &&
        (route.region ?? "").trim() === region,
    ) ?? null;
  const routeCommand = {
    providerProfileId: profile.id,
    routeType: "region" as const,
    region: region || undefined,
    priority: profile.isDefault ? 0 : profile.priority,
    status: "active" as const,
  };
  const route = existingRoute
    ? await services.routes.update(existingRoute.id, routeCommand)
    : await services.routes.create(routeCommand);

  return { account, application, credentials, profile, route };
}
