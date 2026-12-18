import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Eye, EyeOff } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { toast } from "@/components/ui/toast";
import {
  asIpcError,
  connectGoogleDrive,
  disconnectGoogleDrive,
  getCloudBackupStatus,
  listCloudBackups,
  restoreCloudBackup,
  runCloudBackup,
  setAutoBackupEnabled,
  setBackupPassphrase,
  setSyncAttachmentsEnabled,
  type CloudBackupStatus,
} from "../../lib/ipc";
import { useShell } from "../../stores/shell";
import { useVisitDraft } from "../../stores/visitDraft";

export function CloudBackupCard() {
  const queryClient = useQueryClient();
  const showRegistry = useShell((state) => state.showRegistry);
  const clearPatient = useShell((state) => state.clearPatient);
  const status = useQuery({ queryKey: ["cloud-backup"], queryFn: getCloudBackupStatus });
  const [passphrase, setPassphrase] = useState("");
  const [showPass, setShowPass] = useState(false);
  const [remember, setRemember] = useState(true);
  const [restoreOpen, setRestoreOpen] = useState(false);

  function apply(next: CloudBackupStatus) {
    queryClient.setQueryData(["cloud-backup"], next);
  }

  const connect = useMutation({
    mutationFn: connectGoogleDrive,
    onSuccess: (next) => {
      apply(next);
      toast("Google Drive connected");
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });
  const disconnect = useMutation({
    mutationFn: disconnectGoogleDrive,
    onSuccess: (next) => {
      apply(next);
      toast("Google Drive disconnected");
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });
  const savePass = useMutation({
    mutationFn: () => setBackupPassphrase(passphrase, remember),
    onSuccess: (next) => {
      apply(next);
      setPassphrase("");
      toast("Passphrase saved");
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });
  const backup = useMutation({
    mutationFn: () => runCloudBackup(null),
    onSuccess: (next) => {
      apply(next);
      toast(next.lastError ? next.lastError : "Backup uploaded");
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });

  const row = status.data;

  return (
    <Card className="mt-4 max-w-2xl">
      <CardHeader>
        <CardTitle>Cloud Backup</CardTitle>
        {row?.connectedEmail ? <Badge>{row.connectedEmail}</Badge> : <Badge variant="outline">Disconnected</Badge>}
      </CardHeader>
      <CardContent className="space-y-3 text-sm">
        {status.error ? <p className="text-rose-600">{asIpcError(status.error).message}</p> : null}
        {row && !row.hasOAuthConfig ? (
          <p className="rounded-md border border-amber-200 bg-amber-50 px-2 py-1 text-xs text-amber-800">
            Place google_oauth.json in %LOCALAPPDATA%\PulmoEMR\.
          </p>
        ) : null}
        {row?.lastError ? <p className="rounded-md border border-rose-200 bg-rose-50 px-2 py-1 text-xs text-rose-700">{row.lastError}</p> : null}
        <p className="text-xs text-slate-500">
          Last backup {row?.lastBackupAt ? row.lastBackupAt.replace("T", " ").replace("Z", "") : "never"}
          {row?.lastBackupSizeBytes != null ? ` · ${formatSize(row.lastBackupSizeBytes)}` : ""}
        </p>
        <div className="flex flex-wrap gap-2">
          {row?.connectedEmail ? (
            <Button type="button" size="sm" variant="outline" disabled={disconnect.isPending} onClick={() => disconnect.mutate()}>
              Disconnect
            </Button>
          ) : (
            <Button type="button" size="sm" disabled={connect.isPending || row?.hasOAuthConfig === false} onClick={() => connect.mutate()}>
              {connect.isPending ? "Waiting for Google…" : "Connect Google Drive"}
            </Button>
          )}
        </div>
        <label className="flex flex-col gap-1">
          Encryption passphrase
          <span className="flex gap-1">
            <Input
              type={showPass ? "text" : "password"}
              value={passphrase}
              onChange={(event) => setPassphrase(event.target.value)}
              autoComplete="new-password"
            />
            <Button type="button" size="icon" variant="outline" aria-label={showPass ? "Hide passphrase" : "Show passphrase"} onClick={() => setShowPass((open) => !open)}>
              {showPass ? <EyeOff size={14} /> : <Eye size={14} />}
            </Button>
          </span>
        </label>
        <label className="flex items-center gap-2 text-xs text-slate-600">
          <input type="checkbox" checked={remember} onChange={(event) => setRemember(event.target.checked)} />
          Remember on this PC (Windows Credential Manager)
        </label>
        <p className="text-xs text-slate-500">Write this passphrase down—backups cannot be restored without it.</p>
        <Button type="button" size="sm" variant="outline" disabled={savePass.isPending} onClick={() => savePass.mutate()}>
          Save Passphrase
        </Button>
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={row?.autoBackupEnabled ?? true}
            onChange={(event) => {
              void setAutoBackupEnabled(event.target.checked)
                .then(apply)
                .catch((err: unknown) => toast(asIpcError(err).message, "error"));
            }}
          />
          Auto-backup daily on startup
        </label>
        <label className="flex flex-wrap items-center gap-2">
          <input
            type="checkbox"
            checked={row?.syncAttachmentsEnabled ?? false}
            onChange={(event) => {
              void setSyncAttachmentsEnabled(event.target.checked)
                .then(apply)
                .catch((err: unknown) => toast(asIpcError(err).message, "error"));
            }}
          />
          Include patient attachments (X-rays, HRCTs, Lab PDFs)
          <Badge variant="outline">
            {row?.syncedAttachmentCount ?? 0} synced · {row?.pendingAttachmentCount ?? 0} pending
          </Badge>
        </label>
        <div className="flex justify-end gap-2 border-t border-slate-100 pt-3">
          <Button type="button" variant="outline" onClick={() => setRestoreOpen(true)}>
            Restore from Google Drive
          </Button>
          <Button type="button" className="w-auto px-6" disabled={backup.isPending || !row?.connectedEmail} onClick={() => backup.mutate()}>
            {backup.isPending ? "Backing up…" : "Backup Now"}
          </Button>
        </div>
      </CardContent>
      {restoreOpen ? (
        <RestoreDialog
          onClose={() => setRestoreOpen(false)}
          onRestored={async (summary) => {
            useVisitDraft.getState().clear();
            clearPatient();
            await queryClient.invalidateQueries();
            showRegistry();
            const extra = [
              summary.missingOnDrive ? `${summary.missingOnDrive} missing on Drive` : "",
              summary.failedDecryptAttachments ? `${summary.failedDecryptAttachments} attachment decrypt failed` : "",
            ]
              .filter(Boolean)
              .join(" · ");
            toast(`Database restored · ${summary.restoredAttachments} attachment(s)${extra ? ` · ${extra}` : ""}`);
            setRestoreOpen(false);
          }}
        />
      ) : null}
    </Card>
  );
}

function RestoreDialog({
  onClose,
  onRestored,
}: {
  onClose: () => void;
  onRestored: (summary: { restoredAttachments: number; missingOnDrive: number; failedDecryptAttachments: number }) => Promise<void>;
}) {
  const backups = useQuery({ queryKey: ["cloud-backups"], queryFn: listCloudBackups });
  const [fileId, setFileId] = useState("");
  const [passphrase, setPassphrase] = useState("");
  const [withAttachments, setWithAttachments] = useState(true);
  const [confirm, setConfirm] = useState(false);
  const restore = useMutation({
    mutationFn: () => restoreCloudBackup(fileId, passphrase, withAttachments),
    onSuccess: (summary) => {
      void onRestored(summary);
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });

  return (
    <Dialog open onOpenChange={(open) => { if (!open) onClose(); }}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Restore from Google Drive</DialogTitle>
        </DialogHeader>
        <div className="space-y-2 px-3 py-2 text-sm">
          {backups.error ? <p className="text-rose-600">{asIpcError(backups.error).message}</p> : null}
          <select className="h-8 w-full rounded-md border border-slate-300 px-2 text-sm" value={fileId} onChange={(event) => setFileId(event.target.value)}>
            <option value="">Choose a backup</option>
            {(backups.data ?? []).map((file) => (
              <option key={file.id} value={file.id}>
                {file.name}
              </option>
            ))}
          </select>
          <Input type="password" value={passphrase} onChange={(event) => setPassphrase(event.target.value)} placeholder="Passphrase" />
          <label className="flex items-center gap-2 text-xs">
            <input type="checkbox" checked={withAttachments} onChange={(event) => setWithAttachments(event.target.checked)} />
            Also download missing attachments
          </label>
          <label className="flex items-center gap-2 text-xs text-rose-700">
            <input type="checkbox" checked={confirm} onChange={(event) => setConfirm(event.target.checked)} />
            Overwrite local records with this backup
          </label>
        </div>
        <DialogFooter>
          <Button type="button" variant="outline" onClick={onClose}>Cancel</Button>
          <Button type="button" disabled={!fileId || passphrase.trim().length < 8 || !confirm || restore.isPending} onClick={() => {
            useVisitDraft.getState().clear();
            useShell.getState().clearPatient();
            restore.mutate();
          }}>
            {restore.isPending ? "Restoring…" : "Restore"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function formatSize(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
