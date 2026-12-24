import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import type { ProviderAccount } from "../types/providerAccount";
import type { ProviderApplication, ProviderApplicationCommand } from "../types/providerApplication";
import type { ProviderConfigSchema } from "../types/providerSchema";
import { ProviderApplicationForm } from "./ProviderApplicationForm";

/**
 * Provider application management page — pick an account, then list, create,
 * edit and disable its applications (nested backend resource).
 */

export interface ProviderApplicationServicePort {
  list(
    providerAccountId: string,
    params?: { page?: number; limit?: number; cursor?: string; search?: string; sort?: string },
  ): Promise<{ items: ProviderApplication[]; nextCursor?: string | null }>;
  create(
    providerAccountId: string,
    command: ProviderApplicationCommand,
  ): Promise<ProviderApplication>;
  update(
    applicationId: string,
    command: ProviderApplicationCommand,
  ): Promise<ProviderApplication>;
  disable(applicationId: string, reason?: string): Promise<ProviderApplication>;
}

export interface ProviderApplicationPageProps {
  accounts: ProviderAccount[];
  accountsLoading?: boolean;
  schemas: ProviderConfigSchema[];
  services: ProviderApplicationServicePort;
}

export function ProviderApplicationPage({
  accounts,
  accountsLoading,
  schemas,
  services,
}: ProviderApplicationPageProps) {
  const { t } = useTranslation();
  const [selectedAccountId, setSelectedAccountId] = useState<string>("");
  const [applications, setApplications] = useState<ProviderApplication[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const [editingApplication, setEditingApplication] = useState<ProviderApplication | null>(null);

  const effectiveAccountId = selectedAccountId || accounts[0]?.id || "";
  const selectedAccount = accounts.find((account) => account.id === effectiveAccountId) ?? null;
  const schema =
    schemas.find((candidate) => candidate.provider === selectedAccount?.provider) ??
    schemas.find((candidate) => candidate.provider === editingApplication?.provider) ??
    schemas[0] ??
    null;

  const loadApplications = useCallback(
    async (accountId: string) => {
      if (!accountId) {
        setApplications([]);
        return;
      }
      setLoading(true);
      setError(null);
      try {
        const page = await services.list(accountId, { limit: 200 });
        setApplications(page.items);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.applications.failedLoad", "Failed to load applications"),
        );
      } finally {
        setLoading(false);
      }
    },
    [services, t],
  );

  useEffect(() => {
    if (effectiveAccountId) {
      void loadApplications(effectiveAccountId);
    }
  }, [effectiveAccountId, loadApplications]);

  const handleDisable = useCallback(
    async (application: ProviderApplication) => {
      setError(null);
      try {
        await services.disable(application.id);
        await loadApplications(effectiveAccountId);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.applications.failedDisable", "Failed to disable application"),
        );
      }
    },
    [effectiveAccountId, loadApplications, services, t],
  );

  const openCreate = () => {
    setEditingApplication(null);
    setFormOpen(true);
  };

  const openEdit = (application: ProviderApplication) => {
    setEditingApplication(application);
    setFormOpen(true);
  };

  const handleSubmit = useCallback(
    async (command: ProviderApplicationCommand) => {
      if (!effectiveAccountId && !editingApplication) return;
      setError(null);
      try {
        if (editingApplication) {
          await services.update(editingApplication.id, command);
        } else {
          await services.create(effectiveAccountId, command);
        }
        setFormOpen(false);
        setEditingApplication(null);
        await loadApplications(effectiveAccountId);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.applications.failedSave", "Failed to save application"),
        );
      }
    },
    [effectiveAccountId, editingApplication, loadApplications, services, t],
  );

  return (
    <div className="admin-card admin-card-fill">
      <div className="admin-card-header">
        <h2>{t("admin.rtc.applications.title", "Provider Applications")}</h2>
        <div className="admin-card-actions">
          <button
            type="button"
            onClick={openCreate}
            disabled={!effectiveAccountId || !schema}
          >
            {t("admin.rtc.applications.create", "Add application")}
          </button>
        </div>
      </div>
      <div className="admin-filter-bar">
        <select
          value={effectiveAccountId}
          onChange={(event) => {
            setSelectedAccountId(event.target.value);
            setApplications([]);
            setFormOpen(false);
          }}
          disabled={accountsLoading || accounts.length === 0}
          aria-label={t("admin.rtc.accounts.title", "Provider Accounts")}
        >
          {accounts.length === 0 && (
            <option value="">{t("admin.rtc.applications.noAccounts", "No accounts available")}</option>
          )}
          {accounts.map((account) => (
            <option key={account.id} value={account.id}>
              {account.name} ({account.provider})
            </option>
          ))}
        </select>
      </div>
      {error && (
        <div className="admin-error" role="alert">
          {error}
        </div>
      )}
      <div className="admin-table-wrapper">
        <table className="admin-table">
          <thead>
            <tr>
              <th>{t("admin.rtc.applications.col.code", "Code")}</th>
              <th>{t("admin.rtc.applications.col.name", "Name")}</th>
              <th>{t("admin.rtc.applications.col.status", "Status")}</th>
              <th>{t("admin.rtc.applications.col.appId", "App ID")}</th>
              <th>{t("admin.rtc.applications.col.region", "Region")}</th>
              <th>{t("admin.rtc.applications.col.actions", "Actions")}</th>
            </tr>
          </thead>
          <tbody>
            {applications.length === 0 ? (
              <tr>
                <td colSpan={6} className="admin-empty-state">
                  {loading
                    ? t("admin.rtc.applications.loading", "Loading applications...")
                    : t("admin.rtc.applications.empty", "No applications for this account.")}
                </td>
              </tr>
            ) : (
              applications.map((application) => (
                <tr key={application.id}>
                  <td className="admin-cell-primary admin-mono">{application.code}</td>
                  <td>{application.name}</td>
                  <td>
                    <span className={`admin-badge admin-badge-status-${application.status}`}>
                      {t(`admin.rtc.status.${application.status}`, application.status)}
                    </span>
                  </td>
                  <td className="admin-mono">{application.providerApplicationId ?? "-"}</td>
                  <td>{application.region ?? "-"}</td>
                  <td className="admin-cell-actions">
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => openEdit(application)}
                    >
                      {t("admin.rtc.applications.edit", "Edit")}
                    </button>
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => void handleDisable(application)}
                      disabled={application.status !== "active"}
                    >
                      {t("admin.rtc.applications.disable", "Disable")}
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      {formOpen && schema && (
        <div className="admin-dialog-overlay" role="presentation">
          <div className="admin-dialog admin-dialog-wide" role="dialog" aria-modal="true">
            <ProviderApplicationForm
              schema={schema}
              initial={
                editingApplication
                  ? {
                      code: editingApplication.code,
                      name: editingApplication.name,
                      environment: editingApplication.environment,
                      region: editingApplication.region ?? undefined,
                      providerApplicationId: editingApplication.providerApplicationId,
                      providerApplicationIdKind: editingApplication.providerApplicationIdKind,
                      accessEndpoint: editingApplication.accessEndpoint ?? undefined,
                      apiEndpoint: editingApplication.apiEndpoint ?? undefined,
                      apiHost: editingApplication.apiHost ?? undefined,
                      apiVersion: editingApplication.apiVersion ?? undefined,
                      webhookCallbackUrl: editingApplication.webhookCallbackUrl ?? undefined,
                    }
                  : undefined
              }
              onSubmit={(command) => void handleSubmit(command)}
              onCancel={() => {
                setFormOpen(false);
                setEditingApplication(null);
              }}
            />
          </div>
        </div>
      )}
    </div>
  );
}
