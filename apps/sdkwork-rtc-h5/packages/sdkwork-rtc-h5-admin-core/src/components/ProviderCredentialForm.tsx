import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import type { ProviderCredentialCommand } from "../types/providerCredential";
import type { CredentialRoleSchema } from "../types/providerSchema";
import {
  schemaFieldLabel,
  schemaFieldPlaceholder,
  schemaRoleDescription,
  schemaRoleLabel,
} from "../utils/schemaI18n";

interface Props {
  provider: string;
  roles: CredentialRoleSchema[];
  onSubmit: (command: ProviderCredentialCommand) => void;
  onCancel: () => void;
}

function credentialRefForRole(provider: string, role: CredentialRoleSchema): string {
  const field = role.fields?.find((candidate) => candidate.key === "credentialRef");
  const placeholder = (field as { placeholder?: string } | undefined)?.placeholder;
  return placeholder && placeholder.trim().length > 0
    ? placeholder
    : `secret://rtc/${provider}/${role.role}`;
}

export function ProviderCredentialForm({ provider, roles, onSubmit, onCancel }: Props) {
  const { t } = useTranslation();
  const [selectedRole, setSelectedRole] = useState<string | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  const activeRole = roles.find((role) => role.role === selectedRole);

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!activeRole) return;
    const newErrors: Record<string, string> = {};
    for (const field of activeRole.fields) {
      if (field.required && !String(values[field.key] ?? "").trim()) {
        newErrors[field.key] = t("admin.rtc.credentials.fieldRequired", "{{label}} is required", {
          label: schemaFieldLabel(provider, field, t),
        });
      }
    }
    setErrors(newErrors);
    if (Object.keys(newErrors).length > 0) return;

    onSubmit({
      credentialRole: activeRole.role,
      credentialLabel: schemaRoleLabel(provider, activeRole, t),
      credentialRef: credentialRefForRole(provider, activeRole),
      credentialSecret: String(values.credentialRef ?? "").trim() || undefined,
      credentialFingerprint: String(values.credentialFingerprint ?? "").trim() || undefined,
    });
  };

  if (!selectedRole) {
    return (
      <div className="provider-credential-form">
        <h3>{t("admin.rtc.credentials.addTitle", "Add Credential")}</h3>
        <p>{t("admin.rtc.credentials.selectRole", "Select a credential role to configure:")}</p>
        {roles.map((role) => (
          <div key={role.role} className="credential-role-card">
            <button
              type="button"
              className="credential-role-select"
              onClick={() => {
                setSelectedRole(role.role);
                const initial: Record<string, string> = {};
                for (const field of role.fields ?? []) {
                  initial[field.key] = "";
                }
                setValues(initial);
                setErrors({});
              }}
            >
              <strong>{schemaRoleLabel(provider, role, t)}</strong>
              <span>{schemaRoleDescription(provider, role, t)}</span>
            </button>
          </div>
        ))}
        <div className="form-actions">
          <button type="button" onClick={onCancel}>
            {t("admin.rtc.cancel", "Cancel")}
          </button>
        </div>
      </div>
    );
  }

  if (!activeRole) {
    return null;
  }

  return (
    <form className="provider-credential-form" onSubmit={handleSubmit} noValidate>
      <h3>
        {t("admin.rtc.credentials.configureTitle", "Configure {{label}}", {
          label: schemaRoleLabel(provider, activeRole, t),
        })}
      </h3>
      <p>{schemaRoleDescription(provider, activeRole, t)}</p>
      {activeRole.fields.map((field) => (
        <div className="form-field" key={field.key}>
          <label htmlFor={`credential-${field.key}`}>
            {schemaFieldLabel(provider, field, t)}
            {field.required && <span className="required"> *</span>}
          </label>
          <input
            id={`credential-${field.key}`}
            type={field.type === "secret_ref" ? "password" : "text"}
            autoComplete="new-password"
            value={values[field.key] ?? ""}
            onChange={(event) => {
              setValues((current) => ({ ...current, [field.key]: event.target.value }));
              setErrors((current) => {
                if (!current[field.key]) return current;
                const next = { ...current };
                delete next[field.key];
                return next;
              });
            }}
            placeholder={schemaFieldPlaceholder(provider, field, t)}
            className={errors[field.key] ? "field-error" : ""}
            aria-invalid={Boolean(errors[field.key])}
          />
          {errors[field.key] && (
            <span className="field-error-message" role="alert">
              {errors[field.key]}
            </span>
          )}
        </div>
      ))}
      <div className="form-actions">
        <button
          type="button"
          onClick={() => {
            setSelectedRole(null);
            setValues({});
            setErrors({});
          }}
        >
          {t("admin.rtc.back", "Back")}
        </button>
        <button type="button" onClick={onCancel}>
          {t("admin.rtc.cancel", "Cancel")}
        </button>
        <button type="submit" className="primary">
          {t("admin.rtc.credentials.saveCredential", "Save Credential")}
        </button>
      </div>
    </form>
  );
}
