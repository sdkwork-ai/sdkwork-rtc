import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import type { ProviderApplicationCommand } from "../types/providerApplication";
import type { ProviderConfigSchema } from "../types/providerSchema";
import { ProviderSchemaForm, validateSchemaFields } from "./ProviderSchemaForm";

interface Props {
  schema: ProviderConfigSchema;
  initial?: Partial<ProviderApplicationCommand>;
  onSubmit: (command: ProviderApplicationCommand) => void;
  onCancel: () => void;
}

export function ProviderApplicationForm({ schema, initial, onSubmit, onCancel }: Props) {
  const { t } = useTranslation();
  const applicationIdKindField = schema.applicationFields?.find(
    (field) => field.key === "providerApplicationIdKind",
  );
  const defaultApplicationIdKind =
    (typeof applicationIdKindField?.default === "string" && applicationIdKindField.default) ||
    applicationIdKindField?.values?.[0] ||
    "app_id";
  const [values, setValues] = useState<Record<string, unknown>>(() => ({
    code: initial?.code ?? "default",
    name: initial?.name ?? `${schema.displayName ?? schema.provider} App`,
    environment: initial?.environment ?? "production",
    region: initial?.region ?? "",
    providerApplicationId: initial?.providerApplicationId ?? "",
    providerApplicationIdKind:
      initial?.providerApplicationIdKind ?? defaultApplicationIdKind,
    accessEndpoint: initial?.accessEndpoint ?? "",
    apiEndpoint: initial?.apiEndpoint ?? "",
    apiHost: initial?.apiHost ?? "",
    apiVersion: initial?.apiVersion ?? "",
    webhookCallbackUrl: initial?.webhookCallbackUrl ?? "",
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
    const schemaErrors = validateSchemaFields(schema.applicationFields, values, t, schema);
    const mergedErrors = { ...nextErrors, ...schemaErrors };
    setErrors(mergedErrors);
    if (Object.keys(mergedErrors).length > 0) return;
    onSubmit({
      code: String(values.code ?? "").trim(),
      name: String(values.name ?? "").trim(),
      environment: (values.environment as string) || "production",
      region: String(values.region ?? "").trim() || undefined,
      providerApplicationId: String(values.providerApplicationId ?? "").trim(),
      providerApplicationIdKind:
        (values.providerApplicationIdKind as string) || defaultApplicationIdKind,
      accessEndpoint: String(values.accessEndpoint ?? "").trim() || undefined,
      apiEndpoint: String(values.apiEndpoint ?? "").trim() || undefined,
      apiHost: String(values.apiHost ?? "").trim() || undefined,
      apiVersion: String(values.apiVersion ?? "").trim() || undefined,
      webhookCallbackUrl: String(values.webhookCallbackUrl ?? "").trim() || undefined,
      configSnapshot: {},
    });
  };

  return (
    <form className="provider-application-form" onSubmit={handleSubmit} noValidate>
      <h3>
        {t("admin.rtc.applications.form.title", "{{name}} Application", {
          name: schema.displayName ?? schema.provider,
        })}
      </h3>
      <div className="provider-form-grid">
        <div className="form-field">
          <label htmlFor="provider-application-code">
            {t("admin.rtc.form.code", "Code")}
            <span className="required"> *</span>
          </label>
          <input
            id="provider-application-code"
            value={String(values.code ?? "")}
            onChange={(event) => updateValue("code", event.target.value)}
            placeholder="default"
            className={errors.code ? "field-error" : ""}
            aria-invalid={Boolean(errors.code)}
          />
          {errors.code && <span className="field-error-message">{errors.code}</span>}
        </div>
        <div className="form-field">
          <label htmlFor="provider-application-name">
            {t("admin.rtc.form.name", "Name")}
            <span className="required"> *</span>
          </label>
          <input
            id="provider-application-name"
            value={String(values.name ?? "")}
            onChange={(event) => updateValue("name", event.target.value)}
            placeholder={`${schema.displayName ?? schema.provider} App`}
            className={errors.name ? "field-error" : ""}
            aria-invalid={Boolean(errors.name)}
          />
          {errors.name && <span className="field-error-message">{errors.name}</span>}
        </div>
        <div className="form-field">
          <label htmlFor="provider-application-environment">
            {t("admin.rtc.form.environment", "Environment")}
          </label>
          <select
            id="provider-application-environment"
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
          <label htmlFor="provider-application-region">
            {t("admin.rtc.form.region", "Region")}
          </label>
          <input
            id="provider-application-region"
            value={String(values.region ?? "")}
            onChange={(event) => updateValue("region", event.target.value)}
            placeholder="cn-beijing"
          />
        </div>
      </div>
      <ProviderSchemaForm
        schema={schema}
        values={values}
        onChange={setValues}
        section="application"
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
