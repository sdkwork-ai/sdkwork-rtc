import { useState } from "react";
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

  const handleSubmit = () => {
    const nextErrors: Record<string, string> = {};
    if (!String(values.code ?? "").trim()) {
      nextErrors.code = t("admin.rtc.form.required", "This field is required.");
    }
    if (!String(values.name ?? "").trim()) {
      nextErrors.name = t("admin.rtc.form.required", "This field is required.");
    }
    const parsedPriority = Number(values.priority);
    if (!Number.isFinite(parsedPriority) || parsedPriority < 0) {
      nextErrors.priority = t(
        "admin.rtc.schema.minValue",
        "{{label}} must be at least {{min}}",
        {
          label: t("admin.rtc.form.priority", "Priority"),
          min: 0,
        },
      );
    }
    const newErrors = {
      ...nextErrors,
      ...validateSchemaFields(schema.profileFields, values, t, schema),
    };
    setErrors(newErrors);
    if (Object.keys(newErrors).length > 0) return;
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
      priority: Number(values.priority) || 0,
      environment: String(values.environment ?? "production"),
      region: region || undefined,
      providerApplicationId: String(values.providerApplicationId ?? "").trim() || undefined,
      providerAppId: String(values.providerAppId ?? "").trim() || undefined,
      endpoint: String(values.endpoint ?? "").trim() || undefined,
      credentialRef: String(values.credentialRef ?? "").trim() || undefined,
      webhookSecretRef: String(values.webhookSecretRef ?? "").trim() || undefined,
      capabilities: initial?.capabilities ?? capabilitiesFromSchema(schema, region),
      configSnapshot,
    });
  };

  return (
    <div className="provider-profile-form">
      <h3>
        {t("admin.rtc.profiles.form.title", "{{name}} Profile", { name: schema.displayName })}
      </h3>
      <ProviderSchemaForm
        schema={schema}
        values={values}
        onChange={setValues}
        section="profile"
        errors={errors}
      />
      <div className="form-actions">
        <button onClick={onCancel}>{t("admin.rtc.cancel", "Cancel")}</button>
        <button onClick={handleSubmit} className="primary">{t("admin.rtc.save", "Save")}</button>
      </div>
    </div>
  );
}
