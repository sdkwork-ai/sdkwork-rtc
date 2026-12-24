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

function credentialRefForRole(
  provider: string,
  role: CredentialRoleSchema,
): string {
  const field = role.fields?.find((candidate) => candidate.key === "credentialRef");
  const placeholder = (field as { placeholder?: string } | undefined)?.placeholder;
  return placeholder && placeholder.trim().length > 0
    ? placeholder
    : `secret://rtc/${provider}/${role.role}`;
}

export function ProviderCredentialForm({ provider, roles, onSubmit, onCancel }: Props) {
  const { t } = useTranslation();
  const [selectedRole, setSelectedRole] = useState<string | null>(null);
  const [secret, setSecret] = useState("");
  const [fingerprint, setFingerprint] = useState("");
  const [errors, setErrors] = useState<Record<string, string>>({});

  const activeRole = roles.find((role) => role.role === selectedRole);

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!activeRole) return;
    const newErrors: Record<string, string> = {};
    for (const field of activeRole.fields) {
      if (field.required && field.key === "credentialRef" && !secret.trim()) {
        newErrors.secret = t("admin.rtc.credentials.fieldRequired", "{{label}} is required", {
          label: schemaFieldLabel(provider, field, t),
        });
      }
      if (field.required && field.key === "credentialFingerprint" && !fingerprint.trim()) {
        newErrors.fingerprint = t("admin.rtc.credentials.fieldRequired", "{{label}} is required", {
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
      credentialSecret: secret.trim() || undefined,
      credentialFingerprint: fingerprint.trim() || undefined,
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
                setSecret("");
                setFingerprint("");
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

  const primaryField =
    activeRole?.fields.find((field) => field.key === "credentialRef") ??
    activeRole?.fields[0];
  const fingerprintField = activeRole?.fields.find(
    (field) => field.key === "credentialFingerprint",
  );
  const needsFingerprint = Boolean(fingerprintField?.required);

  return (
    <form className="provider-credential-form" onSubmit={handleSubmit} noValidate>
      <h3>
        {t("admin.rtc.credentials.configureTitle", "Configure {{label}}", {
          label: activeRole ? schemaRoleLabel(provider, activeRole, t) : selectedRole,
        })}
      </h3>
      <p>{activeRole ? schemaRoleDescription(provider, activeRole, t) : ""}</p>
      <div className="form-field">
        <label htmlFor="credential-secret">
          {primaryField ? schemaFieldLabel(provider, primaryField, t) : t("admin.rtc.providerCatalog.enterSecret", "Enter secret")}
          <span className="required"> *</span>
        </label>
        <input
          id="credential-secret"
          type="password"
          autoComplete="new-password"
          value={secret}
          onChange={(event) => {
            setSecret(event.target.value);
            setErrors((current) => {
              if (!current.secret) return current;
              const next = { ...current };
              delete next.secret;
              return next;
            });
          }}
          placeholder={
            primaryField
              ? schemaFieldPlaceholder(provider, primaryField, t)
              : t("admin.rtc.providerCatalog.enterSecret", "Enter secret")
          }
          className={errors.secret ? "field-error" : ""}
          aria-invalid={Boolean(errors.secret)}
        />
        {errors.secret && (
          <span className="field-error-message" role="alert">
            {errors.secret}
          </span>
        )}
      </div>
      {fingerprintField && (
        <div className="form-field">
          <label htmlFor="credential-fingerprint">
            {schemaFieldLabel(provider, fingerprintField, t)}
            {needsFingerprint && <span className="required"> *</span>}
          </label>
          <input
            id="credential-fingerprint"
            type="password"
            autoComplete="off"
            value={fingerprint}
            onChange={(event) => {
              setFingerprint(event.target.value);
              setErrors((current) => {
                if (!current.fingerprint) return current;
                const next = { ...current };
                delete next.fingerprint;
                return next;
              });
            }}
            placeholder={schemaFieldPlaceholder(provider, fingerprintField, t)}
            className={errors.fingerprint ? "field-error" : ""}
            aria-invalid={Boolean(errors.fingerprint)}
          />
          {errors.fingerprint && (
            <span className="field-error-message" role="alert">
              {errors.fingerprint}
            </span>
          )}
        </div>
      )}
      <div className="form-actions">
        <button type="button" onClick={() => setSelectedRole(null)}>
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
