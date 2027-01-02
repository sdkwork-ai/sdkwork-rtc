import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import type { ProviderProfileCommand } from "../types/providerProfile";
import type { ProviderConfigSchema } from "../types/providerSchema";
import { ProviderSchemaForm, validateSchemaFields } from "./ProviderSchemaForm";

interface Props {
  schema: ProviderConfigSchema;
  initial?: Partial<ProviderProfileCommand>;
  onSubmit: (command: ProviderProfileCommand) => void;
  onCancel: () => void;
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

export function ProviderProfileForm({ schema, initial, onSubmit, onCancel }: Props) {
  const { t } = useTranslation();
  const [values, setValues] = useState<Record<string, unknown>>(() => ({
    code: initial?.code ?? "default",
    name: initial?.name ?? schema.displayName ?? "",
    isDefault: initial?.isDefault ?? false,
    priority: initial?.priority ?? 100,
    environment: initial?.environment ?? "production",
    region: initial?.region ?? "",
    providerAppId: initial?.providerAppId ?? "",
    providerApplicationId: initial?.providerApplicationId ?? "",
    endpoint: initial?.endpoint ?? "",
    credentialRef: initial?.credentialRef ?? "",
    webhookSecretRef: initial?.webhookSecretRef ?? "",
    ...(typeof initial?.configSnapshot?.credentialTtlSeconds === "number"
      ? { credentialTtlSeconds: initial.configSnapshot.credentialTtlSeconds }
      : {}),
  }));
  const [errors, setErrors] = useState<Record<string, string>>({});

  const updateValue = (key: string, value: unknown) => {
    setValues((current) => ({ ...current, [key]: value }));
    setErrors((current) => {
      if (!current[key]) return current;
      const next = { ...current };
      delete next[key];
      return next;
    });
  };

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const nextErrors: Record<string, string> = {};
    if (!String(values.code ?? "").trim()) {
      nextErrors.code = t("admin.rtc.form.required", "This field is required.");
    }
    if (!String(values.name ?? "").trim()) {
      nextErrors.name = t("admin.rtc.form.required", "This field is required.");
    }
    const parsedPriority = Number(values.priority);
    if (!Number.isFinite(parsedPriority) || parsedPriority < 0) {
      nextErrors.priority = t("admin.rtc.schema.minValue", "{{label}} must be at least {{min}}", {
        label: t("admin.rtc.form.priority", "Priority"),
        min: 0,
      });
    }
    const schemaErrors = validateSchemaFields(schema.profileFields, values, t, schema);
    const mergedErrors = { ...nextErrors, ...schemaErrors };
    setErrors(mergedErrors);
    if (Object.keys(mergedErrors).length > 0) return;
    const region = String(values.region ?? "").trim();
    const configSnapshot: Record<string, unknown> = {
      ...(initial?.configSnapshot ?? {}),
    };
    const ttlValue = values.credentialTtlSeconds;
    if (ttlValue !== undefined && ttlValue !== null && String(ttlValue).trim() !== "") {
      const parsedTtl = Number(ttlValue);
      if (Number.isFinite(parsedTtl) && parsedTtl > 0) {
        configSnapshot.credentialTtlSeconds = parsedTtl;
      } else {
        delete configSnapshot.credentialTtlSeconds;
      }
    } else {
      delete configSnapshot.credentialTtlSeconds;
    }
    onSubmit({
      provider: schema.provider,
      code: String(values.code ?? "").trim(),
      name: String(values.name ?? "").trim(),
      isDefault: Boolean(values.isDefault),
      priority: parsedPriority,
      environment: (values.environment as string) || "production",
      region: region || undefined,
      providerApplicationId:
        String(values.providerApplicationId ?? "").trim() || undefined,
      providerAppId: String(values.providerAppId ?? "").trim() || undefined,
      endpoint: String(values.endpoint ?? "").trim() || undefined,
      credentialRef: String(values.credentialRef ?? "").trim() || undefined,
      webhookSecretRef: String(values.webhookSecretRef ?? "").trim() || undefined,
      capabilities:
        initial?.capabilities ?? capabilitiesFromSchema(schema, region),
      configSnapshot,
    });
  };

  return (
    <form className="provider-profile-form" onSubmit={handleSubmit} noValidate>
      <h3>
        {t("admin.rtc.profiles.form.title", "{{name}} Profile", {
          name: schema.displayName ?? schema.provider,
        })}
      </h3>
      <div className="provider-form-grid">
        <div className="form-field">
          <label htmlFor="provider-profile-code">
            {t("admin.rtc.form.code", "Code")}
            <span className="required"> *</span>
          </label>
          <input
            id="provider-profile-code"
            value={String(values.code ?? "")}
            onChange={(event) => updateValue("code", event.target.value)}
            placeholder="default"
            className={errors.code ? "field-error" : ""}
            aria-invalid={Boolean(errors.code)}
          />
          {errors.code && <span className="field-error-message">{errors.code}</span>}
        </div>
        <div className="form-field">
          <label htmlFor="provider-profile-name">
            {t("admin.rtc.form.name", "Name")}
            <span className="required"> *</span>
          </label>
          <input
            id="provider-profile-name"
            value={String(values.name ?? "")}
            onChange={(event) => updateValue("name", event.target.value)}
            placeholder={schema.displayName ?? schema.provider}
            className={errors.name ? "field-error" : ""}
            aria-invalid={Boolean(errors.name)}
          />
          {errors.name && <span className="field-error-message">{errors.name}</span>}
        </div>
        <div className="form-field">
          <label htmlFor="provider-profile-environment">
            {t("admin.rtc.form.environment", "Environment")}
          </label>
          <select
            id="provider-profile-environment"
            value={String(values.environment ?? "production")}
            onChange={(event) => updateValue("environment", event.target.value)}
          >
            <option value="development">development</option>
            <option value="test">test</option>
            <option value="staging">staging</option>
            <option value="production">production</option>
            <option value="demo">demo</option>
          </select>
        </div>
        <div className="form-field">
          <label htmlFor="provider-profile-priority">
            {t("admin.rtc.form.priority", "Priority")}
          </label>
          <input
            id="provider-profile-priority"
            type="number"
            min={0}
            value={String(values.priority ?? "")}
            onChange={(event) => updateValue("priority", event.target.value)}
            className={errors.priority ? "field-error" : ""}
            aria-invalid={Boolean(errors.priority)}
          />
          {errors.priority && <span className="field-error-message">{errors.priority}</span>}
        </div>
        <div className="form-field provider-default-toggle">
          <label>
            <input
              type="checkbox"
              checked={Boolean(values.isDefault)}
              onChange={(event) => updateValue("isDefault", event.target.checked)}
            />
            {t("admin.rtc.providerCatalog.setDefault", "Use as default provider")}
          </label>
        </div>
      </div>
      <ProviderSchemaForm
        schema={schema}
        values={values}
        onChange={setValues}
        section="profile"
        errors={errors}
      />
      <div className="form-actions">
        <button type="button" onClick={onCancel}>
          {t("admin.rtc.cancel", "Cancel")}
        </button>
        <button type="submit" className="primary">
          {t("admin.rtc.save", "Save")}
        </button>
      </div>
    </form>
  );
}
