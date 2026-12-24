import { useState, useMemo, useCallback, useEffect } from "react";
import { useTranslation } from "react-i18next";
import type { Room, RoomBatchAction } from "../types/room";
import { buildRoomSortParam, parseRoomSortParam, type RoomSortField } from "../types/room";
import { formatDateTime } from "../utils/format";
import { RoomBatchActions } from "./RoomBatchActions";

interface Props {
  rooms: Room[];
  onSelect: (room: Room) => void;
  onBatchAction: (action: RoomBatchAction) => void;
  onRefresh: () => void;
  onTestCall?: (room: Room) => void;
  loading?: boolean;
  sort?: string;
  onSortChange?: (sort: string) => void;
  fetchAllRooms?: () => Promise<Room[]>;
}

export function RoomList({
  rooms,
  onSelect,
  onBatchAction,
  onRefresh,
  onTestCall,
  loading,
  sort,
  onSortChange,
  fetchAllRooms,
}: Props) {
  const { t } = useTranslation();
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const { field: sortField, direction: sortDirection } = parseRoomSortParam(sort);

  useEffect(() => {
    setSelectedIds((current) => {
      const visibleIds = new Set(rooms.map((room) => room.id));
      const next = new Set([...current].filter((id) => visibleIds.has(id)));
      return next.size === current.size ? current : next;
    });
  }, [rooms]);

  const selectedRooms = useMemo(
    () => rooms.filter((r) => selectedIds.has(r.id)),
    [rooms, selectedIds],
  );

  const handleToggleSelect = useCallback((roomId: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(roomId)) {
        next.delete(roomId);
      } else {
        next.add(roomId);
      }
      return next;
    });
  }, []);

  const handleSelectAll = useCallback(() => {
    if (selectedIds.size === rooms.length) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(rooms.map((r) => r.id)));
    }
  }, [rooms, selectedIds.size]);

  const handleClearSelection = useCallback(() => {
    setSelectedIds(new Set());
  }, []);

  const handleSort = useCallback(
    (field: RoomSortField) => {
      if (!onSortChange) {
        return;
      }
      const nextDirection =
        sortField === field ? (sortDirection === "asc" ? "desc" : "asc") : "asc";
      onSortChange(buildRoomSortParam(field, nextDirection));
    },
    [onSortChange, sortDirection, sortField],
  );

  const exportToCsv = useCallback(
    (roomsToExport: Room[]) => {
      const escapeCsvField = (field: string): string => {
        if (field.includes(",") || field.includes('"') || field.includes("\n")) {
          return `"${field.replace(/"/g, '""')}"`;
        }
        return field;
      };
      const headers = [
        t("admin.rtc.rooms.csv.id", "ID"),
        t("admin.rtc.rooms.csv.title", "Title"),
        t("admin.rtc.rooms.csv.status", "Status"),
        t("admin.rtc.rooms.csv.owner", "Owner"),
        t("admin.rtc.rooms.csv.createdAt", "Created At"),
      ];
      const rows = roomsToExport.map((r) => [
        r.id,
        r.title,
        r.status,
        r.ownerUserId,
        r.createdAt ?? "",
      ]);
      const csv = [headers, ...rows]
        .map((row) => row.map(escapeCsvField).join(","))
        .join("\n");
      const blob = new Blob(["\uFEFF" + csv], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `rooms-export-${new Date().toISOString().slice(0, 10)}.csv`;
      a.click();
      URL.revokeObjectURL(url);
    },
    [t],
  );

  const handleExportAll = useCallback(async () => {
    setExporting(true);
    setExportError(null);
    try {
      const roomsToExport = fetchAllRooms ? await fetchAllRooms() : rooms;
      exportToCsv(roomsToExport);
    } catch {
      setExportError(t("admin.rtc.exportFailed", "Export failed"));
    } finally {
      setExporting(false);
    }
  }, [exportToCsv, fetchAllRooms, rooms, t]);

  const handleBatchAction = useCallback(
    (action: RoomBatchAction) => {
      if (action.type === "export") {
        const roomsToExport = rooms.filter((r) => action.roomIds.includes(r.id));
        exportToCsv(roomsToExport);
      } else {
        onBatchAction(action);
      }
    },
    [rooms, onBatchAction, exportToCsv],
  );

  return (
    <div className="room-list-container">
      <div className="room-list-header">
        <div className="room-list-actions">
          <button type="button" onClick={onRefresh} disabled={loading || exporting}>
            {loading ? t("admin.rtc.loadingShort", "Loading...") : t("admin.rtc.refresh", "Refresh")}
          </button>
          <button
            type="button"
            onClick={() => void handleExportAll()}
            disabled={exporting || loading}
          >
            {exporting
              ? t("admin.rtc.exporting", "Exporting...")
              : t("admin.rtc.rooms.exportAll", "Export All")}
          </button>
        </div>
      </div>

      <RoomBatchActions
        selectedRooms={selectedRooms}
        onAction={handleBatchAction}
        onClearSelection={handleClearSelection}
      />

      {exportError && (
        <div className="admin-error" role="alert">
          {exportError}
        </div>
      )}

      <div className="room-list-table-wrapper">
        <table className="room-list-table">
          <thead>
            <tr>
              <th className="col-checkbox">
                <input
                  type="checkbox"
                  aria-label={t("admin.rtc.rooms.batch.selectAll", "Select all rooms")}
                  checked={selectedIds.size === rooms.length && rooms.length > 0}
                  onChange={handleSelectAll}
                />
              </th>
              <th
                className="col-title sortable"
                aria-sort={sortField === "title" ? (sortDirection === "asc" ? "ascending" : "descending") : "none"}
                tabIndex={onSortChange ? 0 : undefined}
                onClick={() => handleSort("title")}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    handleSort("title");
                  }
                }}
              >
                {t("admin.rtc.rooms.col.title", "Title")}{" "}
                {sortField === "title" && (sortDirection === "asc" ? "↑" : "↓")}
              </th>
              <th
                className="col-status sortable"
                aria-sort={sortField === "status" ? (sortDirection === "asc" ? "ascending" : "descending") : "none"}
                tabIndex={onSortChange ? 0 : undefined}
                onClick={() => handleSort("status")}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    handleSort("status");
                  }
                }}
              >
                {t("admin.rtc.rooms.col.status", "Status")}{" "}
                {sortField === "status" && (sortDirection === "asc" ? "↑" : "↓")}
              </th>
              <th className="col-owner">{t("admin.rtc.rooms.col.owner", "Owner")}</th>
              <th
                className="col-created sortable"
                aria-sort={sortField === "createdAt" ? (sortDirection === "asc" ? "ascending" : "descending") : "none"}
                tabIndex={onSortChange ? 0 : undefined}
                onClick={() => handleSort("createdAt")}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    handleSort("createdAt");
                  }
                }}
              >
                {t("admin.rtc.rooms.col.createdAt", "Created")}{" "}
                {sortField === "createdAt" && (sortDirection === "asc" ? "↑" : "↓")}
              </th>
              <th className="col-actions">{t("admin.rtc.rooms.col.actions", "Actions")}</th>
            </tr>
          </thead>
          <tbody>
            {rooms.length === 0 ? (
              <tr>
                <td colSpan={6} className="admin-empty-state">
                  {t("admin.rtc.rooms.empty", "No rooms found. Create your first room to get started.")}
                </td>
              </tr>
            ) : (
              rooms.map((room) => (
                <tr
                  key={room.id}
                  className={`room-row ${selectedIds.has(room.id) ? "selected" : ""}`}
                >
                  <td className="col-checkbox">
                    <input
                      type="checkbox"
                      aria-label={t("admin.rtc.rooms.batch.selectRoom", "Select room {{title}}", {
                        title: room.title,
                      })}
                      checked={selectedIds.has(room.id)}
                      onChange={() => handleToggleSelect(room.id)}
                    />
                  </td>
                  <td className="col-title">
                    <button type="button" className="room-link" onClick={() => onSelect(room)}>
                      {room.title}
                    </button>
                    <span className="room-id">{room.id}</span>
                  </td>
                  <td className="col-status">
                    <span className={`status-badge ${room.status}`}>
                      {t(`admin.rtc.status.${room.status}`, room.status)}
                    </span>
                  </td>
                  <td className="col-owner">{room.ownerUserId}</td>
                  <td className="col-created">{formatDateTime(room.createdAt)}</td>
                  <td className="col-actions">
                    {onTestCall && (
                      <button
                        type="button"
                        className="action-btn"
                        onClick={() => onTestCall(room)}
                      >
                        {t("admin.rtc.rooms.testCall", "测试通话")}
                      </button>
                    )}
                    <button type="button" className="action-btn" onClick={() => onSelect(room)}>
                      {t("admin.rtc.view", "View")}
                    </button>
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>

      <div className="room-list-footer">
        <span>
          {t("admin.rtc.rooms.footer", "{{count}} room(s) displayed | {{selected}} selected", {
            count: rooms.length,
            selected: selectedIds.size,
          })}
        </span>
      </div>
    </div>
  );
}
