import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import type { ProviderAccountCommand } from "../types/providerAccount";
import type { ProviderConfigSchema } from "../types/providerSchema";
import { ProviderSchemaForm, validateSchemaFields } from "./ProviderSchemaForm";

interface Props {
  schema: ProviderConfigSchema;
  initial?: Partial<ProviderAccountCommand>;
  onSubmit: (command: ProviderAccountCommand) => void;
  onCancel: () => void;
}

export function ProviderAccountForm({ schema, initial, onSubmit, onCancel }: Props) {
  const { t } = useTranslation();
  const [values, setValues] = useState<Record<string, unknown>>(() => ({
    code: initial?.code ?? "default",
    name: initial?.name ?? schema.displayName ?? "",
    environment: initial?.environment ?? "production",
    externalTenantId: initial?.externalTenantId ?? "",
    cloudAccountId: initial?.cloudAccountId ?? "",
    projectId: initial?.projectId ?? "",
    resourceGroupId: initial?.resourceGroupId ?? "",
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
    const schemaErrors = validateSchemaFields(schema.accountFields, values, t, schema);
    const mergedErrors = { ...nextErrors, ...schemaErrors };
    setErrors(mergedErrors);
    if (Object.keys(mergedErrors).length > 0) return;
    onSubmit({
      provider: schema.provider,
      code: String(values.code ?? "").trim(),
      name: String(values.name ?? "").trim(),
      environment: (values.environment as string) || "production",
      externalTenantId: String(values.externalTenantId ?? "").trim() || undefined,
      cloudAccountId: String(values.cloudAccountId ?? "").trim() || undefined,
      projectId: String(values.projectId ?? "").trim() || undefined,
      resourceGroupId: String(values.resourceGroupId ?? "").trim() || undefined,
    });
  };

  return (
    <form className="provider-account-form" onSubmit={handleSubmit} noValidate>
      <h3>
        {t("admin.rtc.accounts.form.title", "{{name}} Account", {
          name: schema.displayName ?? schema.provider,
        })}
      </h3>
      <div className="provider-form-grid">
        <div className="form-field">
          <label htmlFor="provider-account-code">
            {t("admin.rtc.form.code", "Code")}
            <span className="required"> *</span>
          </label>
          <input
            id="provider-account-code"
            value={String(values.code ?? "")}
            onChange={(event) => updateValue("code", event.target.value)}
            placeholder="default"
            className={errors.code ? "field-error" : ""}
            aria-invalid={Boolean(errors.code)}
          />
          {errors.code && <span className="field-error-message">{errors.code}</span>}
        </div>
        <div className="form-field">
          <label htmlFor="provider-account-name">
            {t("admin.rtc.form.name", "Name")}
            <span className="required"> *</span>
          </label>
          <input
            id="provider-account-name"
            value={String(values.name ?? "")}
            onChange={(event) => updateValue("name", event.target.value)}
            placeholder={schema.displayName ?? schema.provider}
            className={errors.name ? "field-error" : ""}
            aria-invalid={Boolean(errors.name)}
          />
          {errors.name && <span className="field-error-message">{errors.name}</span>}
        </div>
        <div className="form-field">
          <label htmlFor="provider-account-environment">
            {t("admin.rtc.form.environment", "Environment")}
          </label>
          <select
            id="provider-account-environment"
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
      </div>
      <ProviderSchemaForm
        schema={schema}
        values={values}
        onChange={setValues}
        section="account"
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
