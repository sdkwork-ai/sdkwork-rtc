import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";

import type { ProviderConfigSchema, CredentialRoleSchema } from "../types/providerSchema";
import type { ProviderAccountCommand } from "../types/providerAccount";
import type { ProviderApplicationCommand } from "../types/providerApplication";
import type { ProviderCredentialCommand } from "../types/providerCredential";
import type { ProviderProfileCommand } from "../types/providerProfile";
import { validateSchemaFields } from "./ProviderSchemaForm";
import { RtcProviderBrandTile } from "./RtcProviderBrandTile";
import {
  schemaEnumOptionLabel,
  schemaFieldLabel,
  schemaFieldPlaceholder,
  schemaProviderDescription,
  schemaRoleDescription,
  schemaRoleLabel,
} from "../utils/schemaI18n";

interface Props {
  schema: ProviderConfigSchema;
  onComplete: (config: ProviderWizardResult) => void;
  onCancel: () => void;
}

export interface ProviderWizardResult {
  account: ProviderAccountCommand;
  application: ProviderApplicationCommand;
  credentials: ProviderCredentialCommand[];
  profile: ProviderProfileCommand;
}

type Step = "basic" | "advanced" | "review";

const STEPS: Step[] = ["basic", "advanced", "review"];
const ENVIRONMENTS = ["development", "test", "staging", "production", "demo"] as const;

function stepLabel(step: Step, t: TFunction): string {
  switch (step) {
    case "basic":
      return t("admin.rtc.wizard.step.basic", "Connection");
    case "advanced":
      return t("admin.rtc.wizard.step.advanced", "Advanced");
    case "review":
      return t("admin.rtc.wizard.step.review", "Confirm");
    default:
      return step;
  }
}

function stepHint(step: Step, t: TFunction): string {
  switch (step) {
    case "basic":
      return t("admin.rtc.wizard.step.basicHint", "App ID and secret");
    case "advanced":
      return t("admin.rtc.wizard.step.advancedHint", "Optional");
    case "review":
      return t("admin.rtc.wizard.step.reviewHint", "Save and activate");
    default:
      return "";
  }
}

function defaultValuesFor(
  fields: Array<{ key: string; default?: unknown }> | undefined,
): Record<string, unknown> {
  const result: Record<string, unknown> = {};
  for (const field of fields ?? []) {
    if (field.default !== undefined && field.default !== null) {
      result[field.key] = field.default;
    }
  }
  return result;
}

function credentialRefForRole(schema: ProviderConfigSchema, role: CredentialRoleSchema): string {
  const field = role.fields?.find((candidate) => candidate.key === "credentialRef");
  const placeholder = (field as { placeholder?: string } | undefined)?.placeholder;
  return placeholder && placeholder.trim().length > 0
    ? placeholder
    : `secret://rtc/${schema.provider}/${role.role}`;
}

function profileConfigSnapshot(values: Record<string, unknown>): Record<string, unknown> {
  const snapshot: Record<string, unknown> = {};
  const ttlValue = values.credentialTtlSeconds;
  if (ttlValue !== undefined && ttlValue !== null && String(ttlValue).trim() !== "") {
    const parsedTtl = Number(ttlValue);
    if (Number.isFinite(parsedTtl) && parsedTtl > 0) {
      snapshot.credentialTtlSeconds = parsedTtl;
    }
  }
  return snapshot;
}

function capabilitiesFromSchema(
  schema: ProviderConfigSchema,
  region: string,
): ProviderProfileCommand["capabilities"] {
  const declared = new Set([
    ...(schema.requiredCapabilities ?? []),
    ...(schema.optionalCapabilities ?? []),
  ]);
  const enabled = (capability: string) => declared.has(capability);
  return {
    audio: enabled("media.audio"),
    video: enabled("media.video"),
    live: enabled("live.broadcast") || enabled("live.audience"),
    liveBroadcast: enabled("live.broadcast"),
    liveAudience: enabled("live.audience"),
    cdnRelay: enabled("cdn-relay"),
    screenShare: enabled("screen-share"),
    recording: enabled("recording"),
    webhook: enabled("provider.webhook"),
    activeQuery: enabled("provider.active-query"),
    maxParticipants: undefined,
    supportedRegions: region ? [region] : [],
    providerFeatures: {},
  };
}

export function ProviderConfigWizard({ schema, onComplete, onCancel }: Props) {
  const { t } = useTranslation();
  const displayName = schema.displayName ?? schema.provider;
  const credentialRoles = schema.credentialRoles ?? [];
  const primaryRole =
    credentialRoles.find(
      (role) => role.role === "usersig_signing" || role.role === "rtc_token_signing",
    ) ??
    credentialRoles[0] ??
    null;
  const optionalRoles = credentialRoles.filter((role) => role.role !== primaryRole?.role);
  const appIdField = schema.applicationFields?.find((field) => field.key === "providerApplicationId");
  const regionField = schema.profileFields?.find((field) => field.key === "region");
  const endpointField = schema.profileFields?.find((field) => field.key === "endpoint");
  const [currentStep, setCurrentStep] = useState<Step>("basic");
  const [accountValues, setAccountValues] = useState<Record<string, unknown>>(() => ({
    code: "default",
    name: displayName,
    environment: "production",
    ...defaultValuesFor(schema.accountFields),
  }));
  const [applicationValues, setApplicationValues] = useState<Record<string, unknown>>(() => ({
    code: "default",
    name: `${displayName} App`,
    environment: "production",
    region: "",
    ...defaultValuesFor(schema.applicationFields),
  }));
  const [profileValues, setProfileValues] = useState<Record<string, unknown>>(() => ({
    code: "default",
    name: displayName,
    environment: "production",
    isDefault: true,
    priority: 0,
    ...defaultValuesFor(schema.profileFields),
  }));
  const [selectedCredentialRoles, setSelectedCredentialRoles] = useState<string[]>(() =>
    primaryRole ? [primaryRole.role] : [],
  );
  const [credentialValues, setCredentialValues] = useState<Record<string, Record<string, unknown>>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  const stepIndex = STEPS.indexOf(currentStep);

  const clearError = useCallback((key: string) => {
    setErrors((current) => {
      if (!current[key]) return current;
      const next = { ...current };
      delete next[key];
      return next;
    });
  }, []);

  const validateSecretForRole = (
    role: CredentialRoleSchema,
    newErrors: Record<string, string>,
    required: boolean,
  ) => {
    if (!required) return;
    const roleValues = credentialValues[role.role] ?? {};
    const missingField = (role.fields ?? []).find(
      (field) => field.required && !String(roleValues[field.key] ?? "").trim(),
    );
    if (missingField) {
      newErrors[`credential-${role.role}`] = t(
        "admin.rtc.wizard.credentialSecretRequired",
        "Enter {{field}} for {{role}}.",
        {
          field: schemaFieldLabel(schema.provider, missingField, t),
          role: schemaRoleLabel(schema.provider, role, t),
        },
      );
    }
  };

  const validateCurrentStep = (): boolean => {
    const newErrors: Record<string, string> = {};
    if (currentStep === "basic") {
      const applicationErrors = validateSchemaFields(
        schema.applicationFields ?? [],
        applicationValues,
        t,
        schema,
      );
      for (const [key, message] of Object.entries(applicationErrors)) {
        newErrors[`application-${key}`] = message;
      }
      if (primaryRole) {
        validateSecretForRole(primaryRole, newErrors, true);
      }
    } else if (currentStep === "advanced") {
      if (!String(accountValues.name ?? "").trim()) {
        newErrors["account-name"] = t("admin.rtc.form.required", "This field is required.");
      }
      if (!String(applicationValues.name ?? "").trim()) {
        newErrors["application-name"] = t("admin.rtc.form.required", "This field is required.");
      }
      if (!String(profileValues.name ?? "").trim()) {
        newErrors["profile-name"] = t("admin.rtc.form.required", "This field is required.");
      }
      const parsedPriority = Number(profileValues.priority);
      if (!Number.isFinite(parsedPriority) || parsedPriority < 0) {
        newErrors["profile-priority"] = t(
          "admin.rtc.schema.minValue",
          "{{label}} must be at least {{min}}",
          {
            label: t("admin.rtc.form.priority", "Priority"),
            min: 0,
          },
        );
      }
      const profileForValidation = {
        ...profileValues,
        providerAppId: applicationValues.providerApplicationId,
      };
      for (const [key, message] of Object.entries(
        validateSchemaFields(schema.profileFields ?? [], profileForValidation, t, schema),
      )) {
        newErrors[`profile-${key}`] = message;
      }
      for (const role of optionalRoles) {
        if (!selectedCredentialRoles.includes(role.role)) continue;
        validateSecretForRole(role, newErrors, true);
      }
    }
    setErrors(newErrors);
    return Object.keys(newErrors).length === 0;
  };

  const moveTo = (step: Step) => {
    setCurrentStep(step);
    setErrors({});
  };

  const handleNext = () => {
    if (!validateCurrentStep()) return;
    const nextStep = STEPS[stepIndex + 1];
    if (nextStep) moveTo(nextStep);
  };

  const handleBack = () => {
    const previousStep = STEPS[stepIndex - 1];
    if (previousStep) moveTo(previousStep);
  };

  const handleComplete = () => {
    const providerApplicationId = String(applicationValues.providerApplicationId ?? "").trim();
    const profileRegion =
      String(profileValues.region ?? "").trim() ||
      String(applicationValues.region ?? "").trim() ||
      undefined;
    const kindField = schema.applicationFields?.find(
      (field) => field.key === "providerApplicationIdKind",
    );
    const providerApplicationIdKind =
      String(applicationValues.providerApplicationIdKind ?? "").trim() ||
      String(kindField?.default ?? kindField?.values?.[0] ?? "app_id");
    const webhookRole = credentialRoles.find((role) => role.role === "webhook_signing");
    const primaryCredentialRef = primaryRole ? credentialRefForRole(schema, primaryRole) : undefined;
    const webhookSecretRef = webhookRole
      ? credentialRefForRole(schema, webhookRole)
      : undefined;
    const result: ProviderWizardResult = {
      account: {
        provider: schema.provider,
        code: String(accountValues.code ?? "").trim() || "default",
        name: String(accountValues.name ?? "").trim() || displayName,
        environment: String(accountValues.environment ?? "production"),
        externalTenantId: String(accountValues.externalTenantId ?? "").trim() || undefined,
        cloudAccountId: String(accountValues.cloudAccountId ?? "").trim() || undefined,
        projectId: String(accountValues.projectId ?? "").trim() || undefined,
        resourceGroupId: String(accountValues.resourceGroupId ?? "").trim() || undefined,
      },
      application: {
        code: String(applicationValues.code ?? "").trim() || "default",
        name: String(applicationValues.name ?? "").trim() || displayName,
        environment: String(applicationValues.environment ?? "production"),
        region: profileRegion,
        providerApplicationId,
        providerApplicationIdKind,
        accessEndpoint: String(applicationValues.accessEndpoint ?? "").trim() || undefined,
        apiEndpoint: String(applicationValues.apiEndpoint ?? "").trim() || undefined,
        apiHost: String(applicationValues.apiHost ?? "").trim() || undefined,
        apiVersion: String(applicationValues.apiVersion ?? "").trim() || undefined,
        webhookCallbackUrl: String(applicationValues.webhookCallbackUrl ?? "").trim() || undefined,
        configSnapshot: {},
      },
      credentials: selectedCredentialRoles.map((roleKey) => {
        const role = credentialRoles.find((candidate) => candidate.role === roleKey);
        const roleValues = credentialValues[roleKey] ?? {};
        const primaryField =
          role?.fields?.find((candidate) => candidate.key === "credentialRef") ?? role?.fields?.[0];
        const secondaryField = role?.fields?.find(
          (candidate) => candidate.key === "credentialFingerprint",
        );
        const secret = String(roleValues[primaryField?.key ?? "credentialRef"] ?? "").trim();
        const secondarySecret = String(
          roleValues[secondaryField?.key ?? "credentialFingerprint"] ?? "",
        ).trim();
        return {
          credentialRole: roleKey,
          credentialKind: secondaryField ? "access_key_pair" : "secret_text",
          credentialLabel: role?.label ?? roleKey,
          credentialRef: role ? credentialRefForRole(schema, role) : `secret://rtc/${schema.provider}/${roleKey}`,
          credentialSecret: secret || undefined,
          credentialFingerprint: secondarySecret || undefined,
        };
      }),
      profile: {
        provider: schema.provider,
        code: String(profileValues.code ?? "").trim() || "default",
        name: String(profileValues.name ?? "").trim() || displayName,
        isDefault: Boolean(profileValues.isDefault),
        priority: Number(profileValues.priority) || 0,
        environment: String(profileValues.environment ?? "production"),
        region: profileRegion,
        providerAppId: providerApplicationId || undefined,
        endpoint: String(profileValues.endpoint ?? "").trim() || undefined,
        credentialRef: primaryCredentialRef,
        webhookSecretRef,
        capabilities: capabilitiesFromSchema(schema, profileRegion ?? ""),
        configSnapshot: profileConfigSnapshot(profileValues),
      },
    };
    onComplete(result);
  };

  const autoProvisionItems = [
    {
      key: "account",
      title: t("admin.rtc.wizard.autoAccount", "Provider account"),
      description: t("admin.rtc.wizard.autoAccountDesc", "Cloud account binding for this vendor"),
    },
    {
      key: "application",
      title: t("admin.rtc.wizard.autoApplication", "Application and App ID"),
      description: t("admin.rtc.wizard.autoApplicationDesc", "RTC application record with your App ID"),
    },
    {
      key: "credential",
      title: t("admin.rtc.wizard.autoCredential", "Sealed provider credential"),
      description: t("admin.rtc.wizard.autoCredentialDesc", "Secret is encrypted before storage"),
    },
    {
      key: "profile",
      title: t("admin.rtc.wizard.autoProfile", "Provider profile"),
      description: t("admin.rtc.wizard.autoProfileDesc", "Default profile ready for calls"),
    },
    {
      key: "route",
      title: t("admin.rtc.wizard.autoRoute", "Region route"),
      description: t("admin.rtc.wizard.autoRouteDesc", "Traffic routed to the configured profile"),
    },
  ];

  const primarySecretError = primaryRole ? errors[`credential-${primaryRole.role}`] : undefined;
  const appIdError = errors["application-providerApplicationId"];
  const enabledOptionalCount = selectedCredentialRoles.filter((key) => key !== primaryRole?.role).length;

  return (
    <div className="rtc-wizard">
      <header className="rtc-wizard-header">
        <div className="rtc-wizard-identity">
          <RtcProviderBrandTile providerKind={schema.provider} />
          <div className="rtc-wizard-identity-text">
            <span className="rtc-wizard-eyebrow">
              {t("admin.rtc.wizard.title", "Provider Setup Wizard")}
            </span>
            <h2>
              {t("admin.rtc.wizard.configureTitle", "Configure {{name}}", {
                name: displayName,
              })}
            </h2>
            <p>{schemaProviderDescription(schema.provider, schema.description, t)}</p>
          </div>
        </div>
        <button type="button" className="rtc-wizard-cancel" onClick={onCancel}>
          {t("admin.rtc.cancel", "Cancel")}
        </button>
      </header>

      <ol className="rtc-wizard-steps" aria-label={t("admin.rtc.wizard.stepsLabel", "Setup steps")}>
        {STEPS.map((step, index) => {
          const isActive = index === stepIndex;
          const isCompleted = index < stepIndex;
          return (
            <li
              key={step}
              className={`rtc-wizard-step${isActive ? " is-active" : ""}${isCompleted ? " is-completed" : ""}`}
              aria-current={isActive ? "step" : undefined}
            >
              <button
                type="button"
                className="rtc-wizard-step-button"
                disabled={index > stepIndex}
                onClick={() => {
                  if (index < stepIndex) moveTo(step);
                }}
              >
                <span className="rtc-wizard-step-number">{isCompleted ? "✓" : index + 1}</span>
                <span className="rtc-wizard-step-copy">
                  <strong>{stepLabel(step, t)}</strong>
                  <small>{stepHint(step, t)}</small>
                </span>
              </button>
              {index < STEPS.length - 1 && <span className="rtc-wizard-step-line" aria-hidden="true" />}
            </li>
          );
        })}
      </ol>

      <div className="rtc-wizard-card">
        {currentStep === "basic" && (
          <div className="rtc-wizard-body">
            <div className="rtc-wizard-section-head">
              <h3>{t("admin.rtc.wizard.basicTitle", "Connection details")}</h3>
              <p>
                {t(
                  "admin.rtc.wizard.basicHint",
                  "Only the App ID and provider secret are required. Everything else is provisioned automatically.",
                )}
              </p>
            </div>
            <div className="rtc-wizard-form-grid">
              <div className="rtc-wizard-field">
                <label htmlFor="wizard-app-id">
                  {appIdField ? schemaFieldLabel(schema.provider, appIdField, t) : t("admin.rtc.wizard.appId", "App ID")}
                  <span className="admin-required"> *</span>
                </label>
                <input
                  id="wizard-app-id"
                  type="text"
                  value={String(applicationValues.providerApplicationId ?? "")}
                  onChange={(event) => {
                    setApplicationValues({
                      ...applicationValues,
                      providerApplicationId: event.target.value,
                    });
                    clearError("application-providerApplicationId");
                  }}
                  placeholder={
                    appIdField ? schemaFieldPlaceholder(schema.provider, appIdField, t) : undefined
                  }
                  className={appIdError ? "field-error" : ""}
                  autoFocus
                />
                {appIdError ? (
                  <span className="field-error-message" role="alert">
                    {appIdError}
                  </span>
                ) : (
                  <span className="rtc-wizard-help">
                    {t("admin.rtc.wizard.appIdHelp", "Find this in the provider console under your RTC application.")}
                  </span>
                )}
              </div>
              {primaryRole &&
                (primaryRole.fields ?? []).map((field, index) => (
                  <div className="rtc-wizard-field" key={field.key}>
                    <label htmlFor={`wizard-primary-secret-${field.key}`}>
                      {schemaFieldLabel(schema.provider, field, t)}
                      {field.required && <span className="admin-required"> *</span>}
                    </label>
                    <input
                      id={`wizard-primary-secret-${field.key}`}
                      type="password"
                      autoComplete="new-password"
                      value={String(credentialValues[primaryRole.role]?.[field.key] ?? "")}
                      onChange={(event) => {
                        setCredentialValues({
                          ...credentialValues,
                          [primaryRole.role]: {
                            ...(credentialValues[primaryRole.role] ?? {}),
                            [field.key]: event.target.value,
                          },
                        });
                        clearError(`credential-${primaryRole.role}`);
                      }}
                      placeholder={schemaFieldPlaceholder(schema.provider, field, t)}
                      className={primarySecretError ? "field-error" : ""}
                    />
                    {index === 0 &&
                      (primarySecretError ? (
                        <span className="field-error-message" role="alert">
                          {primarySecretError}
                        </span>
                      ) : (
                        <span className="rtc-wizard-help">
                          {t(
                            "admin.rtc.wizard.secretHelp",
                            "The secret is encrypted before storage and never shown again.",
                          )}
                        </span>
                      ))}
                  </div>
                ))}
            </div>

            <label className="rtc-wizard-toggle">
              <input
                type="checkbox"
                checked={Boolean(profileValues.isDefault)}
                onChange={(event) =>
                  setProfileValues({ ...profileValues, isDefault: event.target.checked })
                }
              />
              <span>
                <strong>{t("admin.rtc.providerCatalog.setDefault", "Use as default provider")}</strong>
                <small>
                  {t(
                    "admin.rtc.wizard.defaultHelp",
                    "Test calls and new sessions prefer this provider profile.",
                  )}
                </small>
              </span>
            </label>

            <div className="rtc-wizard-auto">
              <h4>{t("admin.rtc.wizard.autoTitle", "Provisioned automatically")}</h4>
              <div className="rtc-wizard-auto-grid">
                {autoProvisionItems.map((item) => (
                  <div key={item.key} className="rtc-wizard-auto-item">
                    <span className="rtc-wizard-auto-check" aria-hidden="true">
                      ✓
                    </span>
                    <div>
                      <strong>{item.title}</strong>
                      <small>{item.description}</small>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}

        {currentStep === "advanced" && (
          <div className="rtc-wizard-body">
            <div className="rtc-wizard-section-head">
              <h3>{t("admin.rtc.wizard.advancedTitle", "Advanced settings")}</h3>
              <p>
                {t(
                  "admin.rtc.wizard.advancedBodyHint",
                  "Defaults work for most deployments. Adjust naming, region, priority or optional credentials only when needed.",
                )}
              </p>
            </div>

            <section className="rtc-wizard-section">
              <h4>{t("admin.rtc.wizard.accountApplicationSection", "Account and application")}</h4>
              <div className="rtc-wizard-form-grid">
                <div className="rtc-wizard-field">
                  <label htmlFor="wizard-account-name">
                    {t("admin.rtc.wizard.accountName", "Account name")}
                  </label>
                  <input
                    id="wizard-account-name"
                    value={String(accountValues.name ?? "")}
                    onChange={(event) => {
                      setAccountValues({ ...accountValues, name: event.target.value });
                      clearError("account-name");
                    }}
                    className={errors["account-name"] ? "field-error" : ""}
                  />
                  {errors["account-name"] && (
                    <span className="field-error-message" role="alert">
                      {errors["account-name"]}
                    </span>
                  )}
                </div>
                <div className="rtc-wizard-field">
                  <label htmlFor="wizard-application-name">
                    {t("admin.rtc.wizard.applicationName", "Application name")}
                  </label>
                  <input
                    id="wizard-application-name"
                    value={String(applicationValues.name ?? "")}
                    onChange={(event) => {
                      setApplicationValues({ ...applicationValues, name: event.target.value });
                      clearError("application-name");
                    }}
                    className={errors["application-name"] ? "field-error" : ""}
                  />
                  {errors["application-name"] && (
                    <span className="field-error-message" role="alert">
                      {errors["application-name"]}
                    </span>
                  )}
                </div>
                <div className="rtc-wizard-field">
                  <label htmlFor="wizard-environment">
                    {t("admin.rtc.form.environment", "Environment")}
                  </label>
                  <select
                    id="wizard-environment"
                    value={String(accountValues.environment ?? "production")}
                    onChange={(event) => {
                      const environment = event.target.value;
                      setAccountValues({ ...accountValues, environment });
                      setApplicationValues({ ...applicationValues, environment });
                      setProfileValues({ ...profileValues, environment });
                    }}
                  >
                    {ENVIRONMENTS.map((environment) => (
                      <option key={environment} value={environment}>
                        {environment}
                      </option>
                    ))}
                  </select>
                </div>
                <div className="rtc-wizard-field">
                  <label htmlFor="wizard-region">
                    {regionField
                      ? schemaFieldLabel(schema.provider, regionField, t)
                      : t("admin.rtc.form.region", "Region")}
                  </label>
                  {regionField?.type === "enum" && regionField.values && regionField.values.length > 0 ? (
                    <select
                      id="wizard-region"
                      value={String(profileValues.region ?? regionField.default ?? "")}
                      onChange={(event) =>
                        setProfileValues({ ...profileValues, region: event.target.value })
                      }
                    >
                      {regionField.values.map((value) => (
                        <option key={value} value={value}>
                          {schemaEnumOptionLabel(schema.provider, regionField, value, t)}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <input
                      id="wizard-region"
                      value={String(profileValues.region ?? "")}
                      onChange={(event) =>
                        setProfileValues({ ...profileValues, region: event.target.value })
                      }
                      placeholder={regionField ? schemaFieldPlaceholder(schema.provider, regionField, t) : undefined}
                    />
                  )}
                </div>
              </div>
            </section>

            <section className="rtc-wizard-section">
              <h4>{t("admin.rtc.wizard.profileSection", "Provider profile")}</h4>
              <div className="rtc-wizard-form-grid">
                <div className="rtc-wizard-field">
                  <label htmlFor="wizard-profile-name">
                    {t("admin.rtc.wizard.profileDisplayName", "Profile name")}
                  </label>
                  <input
                    id="wizard-profile-name"
                    value={String(profileValues.name ?? "")}
                    onChange={(event) => {
                      setProfileValues({ ...profileValues, name: event.target.value });
                      clearError("profile-name");
                    }}
                    className={errors["profile-name"] ? "field-error" : ""}
                  />
                  {errors["profile-name"] && (
                    <span className="field-error-message" role="alert">
                      {errors["profile-name"]}
                    </span>
                  )}
                </div>
                <div className="rtc-wizard-field">
                  <label htmlFor="wizard-priority">
                    {t("admin.rtc.form.priority", "Priority")}
                  </label>
                  <input
                    id="wizard-priority"
                    type="number"
                    min={0}
                    value={String(profileValues.priority ?? "")}
                    onChange={(event) => {
                      setProfileValues({ ...profileValues, priority: event.target.value });
                      clearError("profile-priority");
                    }}
                    className={errors["profile-priority"] ? "field-error" : ""}
                  />
                  {errors["profile-priority"] && (
                    <span className="field-error-message" role="alert">
                      {errors["profile-priority"]}
                    </span>
                  )}
                </div>
                {endpointField && (
                  <div className="rtc-wizard-field rtc-wizard-field-wide">
                    <label htmlFor="wizard-endpoint">
                      {schemaFieldLabel(schema.provider, endpointField, t)}
                    </label>
                    <input
                      id="wizard-endpoint"
                      value={String(profileValues.endpoint ?? "")}
                      onChange={(event) =>
                        setProfileValues({ ...profileValues, endpoint: event.target.value })
                      }
                      placeholder={schemaFieldPlaceholder(schema.provider, endpointField, t)}
                    />
                  </div>
                )}
              </div>
            </section>

            {optionalRoles.length > 0 && (
              <details className="rtc-wizard-optional-section">
                <summary>
                  <span>
                    <strong>{t("admin.rtc.providerCatalog.optionalSecrets", "Optional credentials")}</strong>
                    <small>
                      {t(
                        "admin.rtc.providerCatalog.optionalSecretsHint",
                        "Only needed for monitoring, recording and webhooks. Video calls work without them.",
                      )}
                    </small>
                  </span>
                  <span className="rtc-wizard-optional-badge">
                    {t("admin.rtc.wizard.optionalSelected", "{{count}} selected", {
                      count: optionalRoles.filter((role) => selectedCredentialRoles.includes(role.role)).length,
                    })}
                  </span>
                </summary>
                <div className="rtc-wizard-optional-list">
                  {optionalRoles.map((role) => {
                    const checked = selectedCredentialRoles.includes(role.role);
                    const roleError = errors[`credential-${role.role}`];
                    return (
                      <div key={role.role} className={`rtc-wizard-optional-card${checked ? " is-checked" : ""}`}>
                        <label className="rtc-wizard-optional-toggle">
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={(event) => {
                              if (event.target.checked) {
                                setSelectedCredentialRoles([...selectedCredentialRoles, role.role]);
                              } else {
                                setSelectedCredentialRoles(
                                  selectedCredentialRoles.filter((candidate) => candidate !== role.role),
                                );
                                clearError(`credential-${role.role}`);
                              }
                            }}
                          />
                          <span>
                            <strong>{schemaRoleLabel(schema.provider, role, t)}</strong>
                            <small>{schemaRoleDescription(schema.provider, role, t)}</small>
                          </span>
                        </label>
                        {checked &&
                          (role.fields ?? []).map((field, index) => (
                            <div className="rtc-wizard-field" key={field.key}>
                              <label htmlFor={`wizard-credential-${role.role}-${field.key}`}>
                                {schemaFieldLabel(schema.provider, field, t)}
                                {field.required && <span className="admin-required"> *</span>}
                              </label>
                              <input
                                id={`wizard-credential-${role.role}-${field.key}`}
                                type="password"
                                autoComplete="new-password"
                                value={String(credentialValues[role.role]?.[field.key] ?? "")}
                                onChange={(event) => {
                                  setCredentialValues({
                                    ...credentialValues,
                                    [role.role]: {
                                      ...(credentialValues[role.role] ?? {}),
                                      [field.key]: event.target.value,
                                    },
                                  });
                                  clearError(`credential-${role.role}`);
                                }}
                                placeholder={schemaFieldPlaceholder(schema.provider, field, t)}
                                className={roleError ? "field-error" : ""}
                              />
                              {index === 0 && roleError && (
                                <span className="field-error-message" role="alert">
                                  {roleError}
                                </span>
                              )}
                            </div>
                          ))}
                      </div>
                    );
                  })}
                </div>
              </details>
            )}
          </div>
        )}

        {currentStep === "review" && (
          <div className="rtc-wizard-body">
            <div className="rtc-wizard-section-head">
              <h3>{t("admin.rtc.wizard.reviewTitle", "Review configuration")}</h3>
              <p>
                {t(
                  "admin.rtc.wizard.reviewHintLong",
                  "Confirm the details below. Saving activates the provider profile and makes it ready for test calls.",
                )}
              </p>
            </div>
            <div className="rtc-wizard-review-grid">
              <div className="rtc-wizard-review-card">
                <span className="rtc-wizard-review-label">
                  {t("admin.rtc.wizard.reviewProvider", "Provider")}
                </span>
                <div className="rtc-wizard-review-provider">
                  <RtcProviderBrandTile providerKind={schema.provider} size="sm" />
                  <div>
                    <strong>{displayName}</strong>
                    <code>{schema.provider}</code>
                  </div>
                </div>
              </div>
              <div className="rtc-wizard-review-card">
                <span className="rtc-wizard-review-label">
                  {appIdField ? schemaFieldLabel(schema.provider, appIdField, t) : t("admin.rtc.wizard.reviewAppId", "App ID")}
                </span>
                <strong className="rtc-wizard-review-mono">
                  {String(applicationValues.providerApplicationId ?? "")}
                </strong>
              </div>
              <div className="rtc-wizard-review-card">
                <span className="rtc-wizard-review-label">
                  {t("admin.rtc.wizard.reviewRegion", "Region")}
                </span>
                <strong>{String(profileValues.region ?? "") || "default"}</strong>
              </div>
              <div className="rtc-wizard-review-card">
                <span className="rtc-wizard-review-label">
                  {t("admin.rtc.form.environment", "Environment")}
                </span>
                <strong>{String(accountValues.environment ?? "production")}</strong>
              </div>
              <div className="rtc-wizard-review-card">
                <span className="rtc-wizard-review-label">
                  {t("admin.rtc.wizard.reviewDefault", "Default")}
                </span>
                <strong>
                  {profileValues.isDefault
                    ? t("admin.rtc.yes", "Yes")
                    : t("admin.rtc.no", "No")}
                </strong>
              </div>
              <div className="rtc-wizard-review-card">
                <span className="rtc-wizard-review-label">
                  {t("admin.rtc.wizard.reviewCredentials", "Credentials")}
                </span>
                <strong>
                  {t("admin.rtc.wizard.credentialsSummary", "{{count}} configured", {
                    count: selectedCredentialRoles.length,
                  })}
                  {enabledOptionalCount > 0
                    ? ` · ${t("admin.rtc.wizard.optionalCount", "{{count}} optional", {
                        count: enabledOptionalCount,
                      })}`
                    : ""}
                </strong>
              </div>
            </div>
            <div className="rtc-wizard-auto rtc-wizard-auto-compact">
              <h4>{t("admin.rtc.wizard.reviewAutoTitle", "Ready after saving")}</h4>
              <ul className="rtc-wizard-ready-list">
                {autoProvisionItems.map((item) => (
                  <li key={item.key}>
                    <span aria-hidden="true">✓</span>
                    {item.title}
                  </li>
                ))}
              </ul>
            </div>
          </div>
        )}
      </div>

      <footer className="rtc-wizard-footer">
        <button type="button" className="rtc-wizard-btn" onClick={onCancel}>
          {t("admin.rtc.cancel", "Cancel")}
        </button>
        <div className="rtc-wizard-footer-actions">
          {stepIndex > 0 && (
            <button type="button" className="rtc-wizard-btn" onClick={handleBack}>
              {t("admin.rtc.back", "Back")}
            </button>
          )}
          {stepIndex < STEPS.length - 1 ? (
            <button type="button" className="rtc-wizard-btn primary" onClick={handleNext}>
              {t("admin.rtc.wizard.next", "Next")}
            </button>
          ) : (
            <button type="button" className="rtc-wizard-btn primary" onClick={handleComplete}>
              {t("admin.rtc.wizard.finish", "Finish setup")}
            </button>
          )}
        </div>
      </footer>
    </div>
  );
}
