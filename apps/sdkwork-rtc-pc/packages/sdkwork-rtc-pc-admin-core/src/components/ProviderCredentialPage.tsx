import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import type { ProviderAccount } from "../types/providerAccount";
import type { ProviderApplication } from "../types/providerApplication";
import type { ProviderCredential, ProviderCredentialCommand } from "../types/providerCredential";
import type { ProviderConfigSchema } from "../types/providerSchema";
import { formatDateTime } from "../utils/format";
import { ProviderCredentialForm } from "./ProviderCredentialForm";

/**
 * Provider credential management page — pick an account, then an
 * application, then list, create and revoke its credentials (nested backend
 * resource: account → application → credentials).
 */

export interface ProviderCredentialApplicationPort {
  list(
    providerAccountId: string,
    params?: { page?: number; limit?: number; cursor?: string; search?: string; sort?: string },
  ): Promise<{ items: ProviderApplication[]; nextCursor?: string | null }>;
}

export interface ProviderCredentialServicePort {
  list(
    providerApplicationId: string,
    params?: { page?: number; limit?: number; cursor?: string; search?: string; sort?: string },
  ): Promise<{ items: ProviderCredential[]; nextCursor?: string | null }>;
  create(
    providerApplicationId: string,
    command: ProviderCredentialCommand,
  ): Promise<ProviderCredential>;
  revoke(credentialId: string, reason?: string): Promise<ProviderCredential>;
}

export interface ProviderCredentialPageProps {
  accounts: ProviderAccount[];
  accountsLoading?: boolean;
  schemas: ProviderConfigSchema[];
  applicationService: ProviderCredentialApplicationPort;
  services: ProviderCredentialServicePort;
}

export function ProviderCredentialPage({
  accounts,
  accountsLoading,
  schemas,
  applicationService,
  services,
}: ProviderCredentialPageProps) {
  const { t } = useTranslation();
  const [selectedAccountId, setSelectedAccountId] = useState<string>("");
  const [selectedApplicationId, setSelectedApplicationId] = useState<string>("");
  const [applications, setApplications] = useState<ProviderApplication[]>([]);
  const [credentials, setCredentials] = useState<ProviderCredential[]>([]);
  const [loadingApplications, setLoadingApplications] = useState(false);
  const [loadingCredentials, setLoadingCredentials] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);

  const effectiveAccountId = selectedAccountId || accounts[0]?.id || "";
  const selectedAccount = accounts.find((account) => account.id === effectiveAccountId) ?? null;
  const schema =
    schemas.find((candidate) => candidate.provider === selectedAccount?.provider) ?? null;
  const effectiveApplicationId = selectedApplicationId || applications[0]?.id || "";

  const loadApplications = useCallback(
    async (accountId: string) => {
      if (!accountId) {
        setApplications([]);
        setCredentials([]);
        return;
      }
      setLoadingApplications(true);
      setError(null);
      try {
        const page = await applicationService.list(accountId, { limit: 200 });
        setApplications(page.items);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.applications.failedLoad", "Failed to load applications"),
        );
        setApplications([]);
      } finally {
        setLoadingApplications(false);
      }
    },
    [applicationService, t],
  );

  const loadCredentials = useCallback(
    async (applicationId: string) => {
      if (!applicationId) {
        setCredentials([]);
        return;
      }
      setLoadingCredentials(true);
      setError(null);
      try {
        const page = await services.list(applicationId, { limit: 200 });
        setCredentials(page.items);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.credentials.failedLoad", "Failed to load credentials"),
        );
        setCredentials([]);
      } finally {
        setLoadingCredentials(false);
      }
    },
    [services, t],
  );

  useEffect(() => {
    if (effectiveAccountId) {
      void loadApplications(effectiveAccountId);
    }
  }, [effectiveAccountId, loadApplications]);

  useEffect(() => {
    if (effectiveApplicationId) {
      void loadCredentials(effectiveApplicationId);
    }
  }, [effectiveApplicationId, loadCredentials]);

  const handleRevoke = useCallback(
    async (credential: ProviderCredential) => {
      setError(null);
      try {
        await services.revoke(credential.id);
        await loadCredentials(effectiveApplicationId);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.credentials.failedRevoke", "Failed to revoke credential"),
        );
      }
    },
    [effectiveApplicationId, loadCredentials, services, t],
  );

  const handleCreate = useCallback(
    async (command: ProviderCredentialCommand) => {
      if (!effectiveApplicationId) return;
      setError(null);
      try {
        await services.create(effectiveApplicationId, command);
        setFormOpen(false);
        await loadCredentials(effectiveApplicationId);
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : t("admin.rtc.credentials.failedSave", "Failed to save credential"),
        );
      }
    },
    [effectiveApplicationId, loadCredentials, services, t],
  );

  const loading = loadingApplications || loadingCredentials;

  return (
    <div className="admin-card admin-card-fill">
      <div className="admin-card-header">
        <h2>{t("admin.rtc.credentials.title", "Provider Credentials")}</h2>
        <div className="admin-card-actions">
          <button
            type="button"
            onClick={() => setFormOpen(true)}
            disabled={!effectiveApplicationId || !schema?.credentialRoles?.length}
          >
            {t("admin.rtc.credentials.create", "Add credential")}
          </button>
        </div>
      </div>
      <div className="admin-filter-bar">
        <select
          value={effectiveAccountId}
          onChange={(event) => {
            setSelectedAccountId(event.target.value);
            setSelectedApplicationId("");
            setApplications([]);
            setCredentials([]);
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
        <select
          value={effectiveApplicationId}
          onChange={(event) => {
            setSelectedApplicationId(event.target.value);
            setCredentials([]);
          }}
          disabled={loadingApplications || applications.length === 0}
          aria-label={t("admin.rtc.applications.title", "Provider Applications")}
        >
          {applications.length === 0 && (
            <option value="">{t("admin.rtc.credentials.noApplications", "No applications")}</option>
          )}
          {applications.map((application) => (
            <option key={application.id} value={application.id}>
              {application.name} ({application.code})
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
              <th>{t("admin.rtc.credentials.col.role", "Role")}</th>
              <th>{t("admin.rtc.credentials.col.label", "Label")}</th>
              <th>{t("admin.rtc.credentials.col.status", "Status")}</th>
              <th>{t("admin.rtc.credentials.col.expires", "Expires")}</th>
              <th>{t("admin.rtc.credentials.col.actions", "Actions")}</th>
            </tr>
          </thead>
          <tbody>
            {credentials.length === 0 ? (
              <tr>
                <td colSpan={5} className="admin-empty-state">
                  {loading
                    ? t("admin.rtc.credentials.loading", "Loading credentials...")
                    : t("admin.rtc.credentials.empty", "No credentials for this application.")}
                </td>
              </tr>
            ) : (
              credentials.map((credential) => (
                <tr key={credential.id}>
                  <td className="admin-cell-primary">
                    {t(
                      `admin.rtc.credentials.role.${credential.credentialRole}`,
                      credential.credentialRole,
                    )}
                  </td>
                  <td>{credential.credentialLabel ?? "-"}</td>
                  <td>
                    <span className={`admin-badge admin-badge-status-${credential.status}`}>
                      {t(`admin.rtc.status.${credential.status}`, credential.status)}
                    </span>
                  </td>
                  <td>{formatDateTime(credential.expiresAt)}</td>
                  <td className="admin-cell-actions">
                    <button
                      type="button"
                      className="admin-action-btn"
                      onClick={() => void handleRevoke(credential)}
                      disabled={credential.status !== "active"}
                    >
                      {t("admin.rtc.credentials.revoke", "Revoke")}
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
            <ProviderCredentialForm
              provider={schema.provider}
              roles={schema.credentialRoles ?? []}
              onSubmit={(command) => void handleCreate(command)}
              onCancel={() => setFormOpen(false)}
            />
          </div>
        </div>
      )}
    </div>
  );
}
