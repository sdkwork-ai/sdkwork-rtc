import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import type { ProviderConfigSchema, CredentialRoleSchema } from "../types/providerSchema";
import type { ProviderAccountCommand } from "../types/providerAccount";
import type { ProviderApplicationCommand } from "../types/providerApplication";
import type { ProviderCredentialCommand } from "../types/providerCredential";
import type { ProviderProfileCommand } from "../types/providerProfile";
import { ProviderSchemaForm, validateSchemaFields } from "./ProviderSchemaForm";
import {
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

type Step = "account" | "application" | "credentials" | "profile" | "review";

const STEPS: Step[] = ["account", "application", "credentials", "profile", "review"];

function stepLabel(step: Step, t: TFunction): string {
  switch (step) {
    case "account":
      return t("admin.rtc.wizard.step.account", "Account");
    case "application":
      return t("admin.rtc.wizard.step.application", "Application");
    case "credentials":
      return t("admin.rtc.wizard.step.credentials", "Credentials");
    case "profile":
      return t("admin.rtc.wizard.step.profile", "Profile");
    case "review":
      return t("admin.rtc.wizard.step.review", "Review");
    default:
      return step;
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
  const [currentStep, setCurrentStep] = useState<Step>("account");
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
    isDefault: false,
    priority: 100,
    ...defaultValuesFor(schema.profileFields),
  }));
  const [selectedCredentialRoles, setSelectedCredentialRoles] = useState<string[]>([]);
  const [credentialValues, setCredentialValues] = useState<Record<string, Record<string, unknown>>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  const stepIndex = STEPS.indexOf(currentStep);

  const validateCurrentStep = (): boolean => {
    let newErrors: Record<string, string> = {};
    if (currentStep === "account") {
      if (!String(accountValues.code ?? "").trim()) {
        newErrors.code = t("admin.rtc.form.required", "This field is required.");
      }
      if (!String(accountValues.name ?? "").trim()) {
        newErrors.name = t("admin.rtc.form.required", "This field is required.");
      }
      newErrors = {
        ...newErrors,
        ...validateSchemaFields(schema.accountFields, accountValues, t, schema),
      };
    } else if (currentStep === "application") {
      if (!String(applicationValues.code ?? "").trim()) {
        newErrors.code = t("admin.rtc.form.required", "This field is required.");
      }
      if (!String(applicationValues.name ?? "").trim()) {
        newErrors.name = t("admin.rtc.form.required", "This field is required.");
      }
      newErrors = {
        ...newErrors,
        ...validateSchemaFields(schema.applicationFields, applicationValues, t, schema),
      };
    } else if (currentStep === "profile") {
      if (!String(profileValues.code ?? "").trim()) {
        newErrors.code = t("admin.rtc.form.required", "This field is required.");
      }
      if (!String(profileValues.name ?? "").trim()) {
        newErrors.name = t("admin.rtc.form.required", "This field is required.");
      }
      const parsedPriority = Number(profileValues.priority);
      if (!Number.isFinite(parsedPriority) || parsedPriority < 0) {
        newErrors.priority = t("admin.rtc.schema.minValue", "{{label}} must be at least {{min}}", {
          label: t("admin.rtc.form.priority", "Priority"),
          min: 0,
        });
      }
      newErrors = {
        ...newErrors,
        ...validateSchemaFields(schema.profileFields, profileValues, t, schema),
      };
    } else if (currentStep === "credentials") {
      if (selectedCredentialRoles.length === 0) {
        newErrors.credentials = t(
          "admin.rtc.wizard.credentialsRequired",
          "Select at least one credential role to configure.",
        );
      }
      for (const role of schema.credentialRoles ?? []) {
        if (!selectedCredentialRoles.includes(role.role)) continue;
        const hasRequired = role.fields.some((field) => field.required);
        const secret = String(credentialValues[role.role]?.secret ?? "").trim();
        if (hasRequired && !secret) {
          newErrors[`credential-${role.role}`] = t(
            "admin.rtc.wizard.credentialSecretRequired",
            "Enter the secret for {{role}}.",
            { role: schemaRoleLabel(schema.provider, role, t) },
          );
        }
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
    const nextIndex = stepIndex + 1;
    if (nextIndex < STEPS.length) {
      const nextStep = STEPS[nextIndex];
      if (nextStep) moveTo(nextStep);
    }
  };

  const handleBack = () => {
    const prevIndex = stepIndex - 1;
    if (prevIndex >= 0) {
      const previousStep = STEPS[prevIndex];
      if (previousStep) moveTo(previousStep);
    }
  };

  const handleComplete = () => {
    const applicationRegion = String(applicationValues.region ?? "").trim() || undefined;
    const profileRegion = String(profileValues.region ?? "").trim() || applicationRegion;
    const providerApplicationId = String(applicationValues.providerApplicationId ?? "").trim();
    const result: ProviderWizardResult = {
      account: {
        provider: schema.provider,
        code: String(accountValues.code ?? "").trim(),
        name: String(accountValues.name ?? "").trim(),
        environment: String(accountValues.environment ?? "production"),
        externalTenantId: String(accountValues.externalTenantId ?? "").trim() || undefined,
        cloudAccountId: String(accountValues.cloudAccountId ?? "").trim() || undefined,
        projectId: String(accountValues.projectId ?? "").trim() || undefined,
        resourceGroupId: String(accountValues.resourceGroupId ?? "").trim() || undefined,
      },
      application: {
        code: String(applicationValues.code ?? "").trim(),
        name: String(applicationValues.name ?? "").trim(),
        environment: String(applicationValues.environment ?? "production"),
        region: applicationRegion,
        providerApplicationId,
        providerApplicationIdKind:
          String(applicationValues.providerApplicationIdKind ?? "app_id") || "app_id",
        accessEndpoint: String(applicationValues.accessEndpoint ?? "").trim() || undefined,
        apiEndpoint: String(applicationValues.apiEndpoint ?? "").trim() || undefined,
        apiHost: String(applicationValues.apiHost ?? "").trim() || undefined,
        apiVersion: String(applicationValues.apiVersion ?? "").trim() || undefined,
        webhookCallbackUrl:
          String(applicationValues.webhookCallbackUrl ?? "").trim() || undefined,
        configSnapshot: {},
      },
      credentials: selectedCredentialRoles.map((roleKey) => {
        const role = schema.credentialRoles.find((candidate) => candidate.role === roleKey);
        const secret = String(credentialValues[roleKey]?.secret ?? "").trim() || undefined;
        return {
          credentialRole: roleKey,
          credentialLabel: role?.label ?? roleKey,
          credentialRef: role ? credentialRefForRole(schema, role) : `secret://rtc/${schema.provider}/${roleKey}`,
          credentialSecret: secret,
        };
      }),
      profile: {
        provider: schema.provider,
        code: String(profileValues.code ?? "").trim(),
        name: String(profileValues.name ?? "").trim(),
        isDefault: Boolean(profileValues.isDefault),
        priority: Number(profileValues.priority) || 0,
        environment: String(profileValues.environment ?? "production"),
        region: profileRegion,
        providerAppId:
          String(profileValues.providerAppId ?? "").trim() || providerApplicationId || undefined,
        endpoint: String(profileValues.endpoint ?? "").trim() || undefined,
        credentialRef: String(profileValues.credentialRef ?? "").trim() || undefined,
        webhookSecretRef: String(profileValues.webhookSecretRef ?? "").trim() || undefined,
        capabilities: capabilitiesFromSchema(schema, profileRegion ?? ""),
        configSnapshot: {},
      },
    };
    onComplete(result);
  };

  const renderFieldErrors = () => {
    const fieldErrorKeys = ["code", "name", "priority", "credentials"];
    const visible = fieldErrorKeys.filter((key) => errors[key]);
    if (visible.length === 0) return null;
    return (
      <div className="admin-error" role="alert">
        {visible.map((key) => (
          <div key={key}>{errors[key]}</div>
        ))}
      </div>
    );
  };

  return (
    <div className="provider-config-wizard">
      <div className="wizard-header">
        <h2>
          {t("admin.rtc.wizard.configureTitle", "Configure {{name}}", {
            name: displayName,
          })}
        </h2>
        <p>{schemaProviderDescription(schema.provider, schema.description, t)}</p>
      </div>

      <ol className="wizard-steps" aria-label={t("admin.rtc.wizard.stepsLabel", "Setup steps")}>
        {STEPS.map((step, index) => (
          <li
            key={step}
            className={`wizard-step ${index === stepIndex ? "active" : ""} ${
              index < stepIndex ? "completed" : ""
            }`}
            aria-current={index === stepIndex ? "step" : undefined}
          >
            <span className="step-number">{index + 1}</span>
            <span className="step-label">{stepLabel(step, t)}</span>
          </li>
        ))}
      </ol>

      <div className="wizard-content">
        {renderFieldErrors()}
        {currentStep === "account" && (
          <div>
            <h3>{t("admin.rtc.wizard.accountTitle", "Provider Account")}</h3>
            <p>
              {t("admin.rtc.wizard.accountHint", "Configure the cloud account for {{name}}", {
                name: displayName,
              })}
            </p>
            <div className="provider-form-grid">
              <div className="form-field">
                <label htmlFor="wizard-account-code">
                  {t("admin.rtc.form.code", "Code")}
                  <span className="required"> *</span>
                </label>
                <input
                  id="wizard-account-code"
                  value={String(accountValues.code ?? "")}
                  onChange={(event) =>
                    setAccountValues({ ...accountValues, code: event.target.value })
                  }
                  placeholder="default"
                  className={errors.code ? "field-error" : ""}
                />
              </div>
              <div className="form-field">
                <label htmlFor="wizard-account-name">
                  {t("admin.rtc.form.name", "Name")}
                  <span className="required"> *</span>
                </label>
                <input
                  id="wizard-account-name"
                  value={String(accountValues.name ?? "")}
                  onChange={(event) =>
                    setAccountValues({ ...accountValues, name: event.target.value })
                  }
                  className={errors.name ? "field-error" : ""}
                />
              </div>
              <div className="form-field">
                <label htmlFor="wizard-account-environment">
                  {t("admin.rtc.form.environment", "Environment")}
                </label>
                <select
                  id="wizard-account-environment"
                  value={String(accountValues.environment ?? "production")}
                  onChange={(event) =>
                    setAccountValues({ ...accountValues, environment: event.target.value })
                  }
                >
                  <option value="development">development</option>
                  <option value="test">test</option>
                  <option value="staging">staging</option>
                  <option value="production">production</option>
                  <option value="demo">demo</option>
                </select>
              </div>
            </div>
            <ProviderSchemaForm
              schema={schema}
              values={accountValues}
              onChange={setAccountValues}
              section="account"
              errors={errors}
            />
          </div>
        )}

        {currentStep === "application" && (
          <div>
            <h3>{t("admin.rtc.wizard.applicationTitle", "Provider Application")}</h3>
            <p>
              {t("admin.rtc.wizard.applicationHint", "Configure the RTC application for {{name}}", {
                name: displayName,
              })}
            </p>
            <div className="provider-form-grid">
              <div className="form-field">
                <label htmlFor="wizard-application-code">
                  {t("admin.rtc.form.code", "Code")}
                  <span className="required"> *</span>
                </label>
                <input
                  id="wizard-application-code"
                  value={String(applicationValues.code ?? "")}
                  onChange={(event) =>
                    setApplicationValues({ ...applicationValues, code: event.target.value })
                  }
                  placeholder="default"
                  className={errors.code ? "field-error" : ""}
                />
              </div>
              <div className="form-field">
                <label htmlFor="wizard-application-name">
                  {t("admin.rtc.form.name", "Name")}
                  <span className="required"> *</span>
                </label>
                <input
                  id="wizard-application-name"
                  value={String(applicationValues.name ?? "")}
                  onChange={(event) =>
                    setApplicationValues({ ...applicationValues, name: event.target.value })
                  }
                  className={errors.name ? "field-error" : ""}
                />
              </div>
              <div className="form-field">
                <label htmlFor="wizard-application-environment">
                  {t("admin.rtc.form.environment", "Environment")}
                </label>
                <select
                  id="wizard-application-environment"
                  value={String(applicationValues.environment ?? "production")}
                  onChange={(event) =>
                    setApplicationValues({ ...applicationValues, environment: event.target.value })
                  }
                >
                  <option value="development">development</option>
                  <option value="test">test</option>
                  <option value="staging">staging</option>
                  <option value="production">production</option>
                  <option value="demo">demo</option>
                </select>
              </div>
              <div className="form-field">
                <label htmlFor="wizard-application-region">
                  {t("admin.rtc.form.region", "Region")}
                </label>
                <input
                  id="wizard-application-region"
                  value={String(applicationValues.region ?? "")}
                  onChange={(event) =>
                    setApplicationValues({ ...applicationValues, region: event.target.value })
                  }
                  placeholder="cn-beijing"
                />
              </div>
            </div>
            <ProviderSchemaForm
              schema={schema}
              values={applicationValues}
              onChange={setApplicationValues}
              section="application"
              errors={errors}
            />
          </div>
        )}

        {currentStep === "credentials" && (
          <div>
            <h3>{t("admin.rtc.wizard.credentialsTitle", "Provider Credentials")}</h3>
            <p>
              {t(
                "admin.rtc.wizard.credentialsHint",
                "Select and configure credential roles for {{name}}",
                { name: displayName },
              )}
            </p>
            {schema.credentialRoles.map((role) => {
              const checked = selectedCredentialRoles.includes(role.role);
              const roleError = errors[`credential-${role.role}`];
              return (
                <div key={role.role} className="credential-role-card">
                  <label className="credential-role-toggle">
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
                          setErrors((current) => {
                            const next = { ...current };
                            delete next[`credential-${role.role}`];
                            return next;
                          });
                        }
                      }}
                    />
                    <strong>{schemaRoleLabel(schema.provider, role, t)}</strong>
                  </label>
                  <p>{schemaRoleDescription(schema.provider, role, t)}</p>
                  {checked && (
                    <div className="credential-fields">
                      <div className="form-field">
                        <label htmlFor={`wizard-credential-${role.role}`}>
                          {role.fields?.[0]
                            ? schemaFieldLabel(schema.provider, role.fields[0], t)
                            : t("admin.rtc.providerCatalog.enterSecret", "Enter secret")}
                          {role.fields?.some((field) => field.required) && (
                            <span className="required"> *</span>
                          )}
                        </label>
                        <input
                          id={`wizard-credential-${role.role}`}
                          type="password"
                          autoComplete="new-password"
                          value={String(credentialValues[role.role]?.secret ?? "")}
                          onChange={(event) => {
                            setCredentialValues({
                              ...credentialValues,
                              [role.role]: { secret: event.target.value },
                            });
                            setErrors((current) => {
                              if (!current[`credential-${role.role}`]) return current;
                              const next = { ...current };
                              delete next[`credential-${role.role}`];
                              return next;
                            });
                          }}
                          placeholder={
                            role.fields?.[0]
                              ? schemaFieldPlaceholder(schema.provider, role.fields[0], t)
                              : t("admin.rtc.providerCatalog.enterSecret", "Enter secret")
                          }
                          className={roleError ? "field-error" : ""}
                        />
                        {roleError && (
                          <span className="field-error-message" role="alert">
                            {roleError}
                          </span>
                        )}
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}

        {currentStep === "profile" && (
          <div>
            <h3>{t("admin.rtc.wizard.profileTitle", "Provider Profile")}</h3>
            <p>
              {t("admin.rtc.wizard.profileHint", "Configure the RTC provider profile for {{name}}", {
                name: displayName,
              })}
            </p>
            <div className="provider-form-grid">
              <div className="form-field">
                <label htmlFor="wizard-profile-code">
                  {t("admin.rtc.form.code", "Code")}
                  <span className="required"> *</span>
                </label>
                <input
                  id="wizard-profile-code"
                  value={String(profileValues.code ?? "")}
                  onChange={(event) =>
                    setProfileValues({ ...profileValues, code: event.target.value })
                  }
                  placeholder="default"
                  className={errors.code ? "field-error" : ""}
                />
              </div>
              <div className="form-field">
                <label htmlFor="wizard-profile-name">
                  {t("admin.rtc.form.name", "Name")}
                  <span className="required"> *</span>
                </label>
                <input
                  id="wizard-profile-name"
                  value={String(profileValues.name ?? "")}
                  onChange={(event) =>
                    setProfileValues({ ...profileValues, name: event.target.value })
                  }
                  className={errors.name ? "field-error" : ""}
                />
              </div>
              <div className="form-field">
                <label htmlFor="wizard-profile-environment">
                  {t("admin.rtc.form.environment", "Environment")}
                </label>
                <select
                  id="wizard-profile-environment"
                  value={String(profileValues.environment ?? "production")}
                  onChange={(event) =>
                    setProfileValues({ ...profileValues, environment: event.target.value })
                  }
                >
                  <option value="development">development</option>
                  <option value="test">test</option>
                  <option value="staging">staging</option>
                  <option value="production">production</option>
                  <option value="demo">demo</option>
                </select>
              </div>
              <div className="form-field">
                <label htmlFor="wizard-profile-priority">
                  {t("admin.rtc.form.priority", "Priority")}
                </label>
                <input
                  id="wizard-profile-priority"
                  type="number"
                  min={0}
                  value={String(profileValues.priority ?? "")}
                  onChange={(event) =>
                    setProfileValues({ ...profileValues, priority: event.target.value })
                  }
                  className={errors.priority ? "field-error" : ""}
                />
              </div>
              <div className="form-field provider-default-toggle">
                <label>
                  <input
                    type="checkbox"
                    checked={Boolean(profileValues.isDefault)}
                    onChange={(event) =>
                      setProfileValues({ ...profileValues, isDefault: event.target.checked })
                    }
                  />
                  {t("admin.rtc.providerCatalog.setDefault", "Use as default provider")}
                </label>
              </div>
            </div>
            <ProviderSchemaForm
              schema={schema}
              values={profileValues}
              onChange={setProfileValues}
              section="profile"
              errors={errors}
            />
          </div>
        )}

        {currentStep === "review" && (
          <div>
            <h3>{t("admin.rtc.wizard.reviewTitle", "Review Configuration")}</h3>
            <div className="review-section">
              <h4>{t("admin.rtc.wizard.reviewAccount", "Account")}</h4>
              <dl>
                <dt>{t("admin.rtc.wizard.reviewProvider", "Provider")}</dt>
                <dd>{schema.provider}</dd>
                <dt>{t("admin.rtc.wizard.reviewCode", "Code")}</dt>
                <dd>{String(accountValues.code ?? "")}</dd>
                <dt>{t("admin.rtc.wizard.reviewName", "Name")}</dt>
                <dd>{String(accountValues.name ?? "")}</dd>
                <dt>{t("admin.rtc.wizard.reviewEnvironment", "Environment")}</dt>
                <dd>{String(accountValues.environment ?? "")}</dd>
              </dl>
            </div>
            <div className="review-section">
              <h4>{t("admin.rtc.wizard.reviewApplication", "Application")}</h4>
              <dl>
                <dt>{t("admin.rtc.wizard.reviewAppId", "App ID")}</dt>
                <dd>{String(applicationValues.providerApplicationId ?? "")}</dd>
                <dt>{t("admin.rtc.wizard.reviewRegion", "Region")}</dt>
                <dd>{String(applicationValues.region ?? "") || "default"}</dd>
              </dl>
            </div>
            <div className="review-section">
              <h4>{t("admin.rtc.wizard.reviewCredentials", "Credentials")}</h4>
              <ul>
                {selectedCredentialRoles.map((roleKey) => {
                  const role = schema.credentialRoles.find((candidate) => candidate.role === roleKey);
                  return (
                    <li key={roleKey}>
                      {role ? schemaRoleLabel(schema.provider, role, t) : roleKey}
                    </li>
                  );
                })}
              </ul>
            </div>
            <div className="review-section">
              <h4>{t("admin.rtc.wizard.reviewProfile", "Profile")}</h4>
              <dl>
                <dt>{t("admin.rtc.wizard.reviewCode", "Code")}</dt>
                <dd>{String(profileValues.code ?? "")}</dd>
                <dt>{t("admin.rtc.wizard.reviewDefault", "Default")}</dt>
                <dd>
                  {profileValues.isDefault
                    ? t("admin.rtc.yes", "Yes")
                    : t("admin.rtc.no", "No")}
                </dd>
                <dt>{t("admin.rtc.wizard.reviewRegion", "Region")}</dt>
                <dd>{String(profileValues.region ?? "") || "default"}</dd>
              </dl>
            </div>
          </div>
        )}
      </div>

      <div className="wizard-actions">
        <button type="button" onClick={onCancel}>
          {t("admin.rtc.cancel", "Cancel")}
        </button>
        {stepIndex > 0 && (
          <button type="button" onClick={handleBack}>
            {t("admin.rtc.back", "Back")}
          </button>
        )}
        {stepIndex < STEPS.length - 1 && (
          <button type="button" onClick={handleNext} className="primary">
            {t("admin.rtc.wizard.next", "Next")}
          </button>
        )}
        {stepIndex === STEPS.length - 1 && (
          <button type="button" onClick={handleComplete} className="primary">
            {t("admin.rtc.wizard.complete", "Complete Setup")}
          </button>
        )}
      </div>
    </div>
  );
}
