import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";

import type { ProviderRouteCommand } from "../types/providerRoute";

interface Props {
  profileIds: string[];
  onSubmit: (command: ProviderRouteCommand) => void;
  onCancel: () => void;
}

export function ProviderRouteForm({ profileIds, onSubmit, onCancel }: Props) {
  const { t } = useTranslation();
  const [providerProfileId, setProviderProfileId] = useState(profileIds[0] ?? "");
  const [region, setRegion] = useState("");
  const [priority, setPriority] = useState("100");
  const [errors, setErrors] = useState<Record<string, string>>({});

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const nextErrors: Record<string, string> = {};
    if (!providerProfileId.trim()) {
      nextErrors.providerProfileId = t("admin.rtc.form.required", "This field is required.");
    }
    const parsedPriority = Number(priority);
    if (!Number.isFinite(parsedPriority) || parsedPriority < 0) {
      nextErrors.priority = t("admin.rtc.schema.minValue", "{{label}} must be at least {{min}}", {
        label: t("admin.rtc.form.priority", "Priority"),
        min: 0,
      });
    }
    setErrors(nextErrors);
    if (Object.keys(nextErrors).length > 0) return;
    onSubmit({
      providerProfileId: providerProfileId.trim(),
      routeType: "region",
      region: region.trim() || undefined,
      priority: parsedPriority,
    });
  };

  return (
    <form className="provider-route-form" onSubmit={handleSubmit} noValidate>
      <h3>{t("admin.rtc.routes.form.title", "Add Provider Route")}</h3>
      <div className="provider-form-grid">
        <div className="form-field">
          <label htmlFor="route-profile">
            {t("admin.rtc.routes.form.profile", "Provider Profile")}
            <span className="required"> *</span>
          </label>
          <select
            id="route-profile"
            value={providerProfileId}
            onChange={(event) => setProviderProfileId(event.target.value)}
            className={errors.providerProfileId ? "field-error" : ""}
            aria-invalid={Boolean(errors.providerProfileId)}
            disabled={profileIds.length === 0}
          >
            {profileIds.length === 0 && (
              <option value="">{t("admin.rtc.empty", "No records found.")}</option>
            )}
            {profileIds.map((id) => (
              <option key={id} value={id}>
                {id}
              </option>
            ))}
          </select>
          {errors.providerProfileId && (
            <span className="field-error-message">{errors.providerProfileId}</span>
          )}
        </div>
        <div className="form-field">
          <label htmlFor="route-type">
            {t("admin.rtc.routes.form.routeType", "Route Type")}
          </label>
          <input id="route-type" type="text" value="region" readOnly />
        </div>
        <div className="form-field">
          <label htmlFor="route-region">
            {t("admin.rtc.routes.form.region", "Region")}
          </label>
          <input
            id="route-region"
            type="text"
            value={region}
            onChange={(event) => setRegion(event.target.value)}
            placeholder={t("admin.rtc.routes.form.regionPlaceholder", "cn-beijing")}
          />
        </div>
        <div className="form-field">
          <label htmlFor="route-priority">
            {t("admin.rtc.routes.form.priority", "Priority")}
          </label>
          <input
            id="route-priority"
            type="number"
            min={0}
            value={priority}
            onChange={(event) => setPriority(event.target.value)}
            className={errors.priority ? "field-error" : ""}
            aria-invalid={Boolean(errors.priority)}
          />
          {errors.priority && <span className="field-error-message">{errors.priority}</span>}
        </div>
      </div>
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
