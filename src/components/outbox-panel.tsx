import { dismissSendUndoToast } from "@/lib/send-undo-toast";
import { dateLocale, t } from "@/lib/i18n";
import { useConfirmation } from "@/hooks/use-confirmation";
import { useResponsivePageSize } from "@/hooks/use-responsive-page-size";
import { useEffect, useRef, useState } from "react";
import {
  Eye,
  AlertCircle,
  CheckCircle2,
  History,
  LoaderCircle,
  Clock3,
} from "lucide-react";
import type { Compose, OutboxRecord } from "@/lib/types";
import { call } from "@/lib/api";
import { addressTokens, displayAddress, parseAddresses } from "@/lib/addresses";
import { Button } from "./ui/button";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "./ui/empty";
import { ScrollArea } from "./ui/scroll-area";
import { SidebarTrigger } from "./ui/sidebar";
import { toast } from "sonner";
import { localDateTime, scheduledIso } from "@/lib/schedule-time";
import { SchedulePicker } from "./schedule-picker";
import { Badge } from "./ui/badge";
import { Progress } from "./ui/progress";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import { TaskRefreshButton } from "./task-panel-header";
import { TaskCellText, TaskDataTable } from "./task-data-table";

const uploadLabels: Record<string, string> = {
  get queued() {
    return t("outbox.waitingSaveServer");
  },
  get preparing() {
    return t("outbox.checkingSentFolder");
  },
  get submitted() {
    return t("outbox.uploadSubmitted");
  },
  get confirmed() {
    return t("outbox.receiptSavedAwaitingVerification");
  },
  get verifying() {
    return t("outbox.checkingServerCopy");
  },
  get checking() {
    return t("outbox.awaitingReadVerification");
  },
  get completed() {
    return t("outbox.serverSentCopyVerified");
  },
  get blocked() {
    return t("outbox.notUploadedNeedsAttention");
  },
  get uncertain() {
    return t("outbox.saveResultUnconfirmed");
  },
};

const labels = {
  get sending() {
    return t("outbox.sending");
  },
  get sent() {
    return t("outbox.sentSmtpConfirmed");
  },
  get failed() {
    return t("notification.send.failed");
  },
  get uncertain() {
    return t("common.resultUnconfirmed");
  },
  get scheduled() {
    return t("outbox.scheduled");
  },
  get overdue() {
    return t("outbox.scheduledTimeMissed");
  },
  get paused() {
    return t("outbox.schedulePaused");
  },
  get cancelled() {
    return t("outbox.scheduleCanceled");
  },
};

function displayTime(value: string) {
  return value
    ? new Date(value).toLocaleString(dateLocale(), { hour12: false })
    : "";
}

function OutboxAddressList({ value }: { value: string }) {
  const tokens = addressTokens(value).filter(Boolean);
  return (
    <ul className="outbox-detail-address-list">
      {tokens.map((token, index) => {
        const address = parseAddresses(token)[0];
        const label = address ? displayAddress(address) : token;
        return (
          <li key={`${index}:${token}`} className="outbox-detail-address">
            <span title={label}>{label}</span>
          </li>
        );
      })}
    </ul>
  );
}

function OutboxRecipientCell({ record }: { record: OutboxRecord }) {
  const groups = [
    { label: t("common.to"), value: record.draft.to || "" },
    { label: t("common.cc"), value: record.draft.cc || "" },
    { label: t("common.bcc"), value: record.draft.bcc || "" },
  ].map((group) => ({
    ...group,
    tokens: addressTokens(group.value).filter(Boolean),
  }));
  const primary = groups.find((group) => group.tokens.length);
  if (!primary) return null;

  const firstToken = primary.tokens[0];
  const address = parseAddresses(firstToken)[0];
  const firstLabel = address ? displayAddress(address) : firstToken;
  const remaining = primary.tokens.length - 1;
  const detail = groups
    .filter((group) => group.tokens.length)
    .map((group) => `${group.label}${group.tokens.join(", ")}`)
    .join("\n");

  return (
    <span className="outbox-recipient-cell" title={detail} aria-label={detail}>
      <span>{firstLabel}</span>
      {remaining > 0 && (
        <span className="outbox-recipient-count" aria-hidden="true">
          +{remaining}
        </span>
      )}
    </span>
  );
}

export function OutboxPanel({
  onDraft,
}: {
  onDraft: (draft: Compose) => void;
}) {
  const { askConfirmation, confirmationDialog } = useConfirmation();
  const [records, setRecords] = useState<OutboxRecord[]>([]),
    [busy, setBusy] = useState(""),
    [loading, setLoading] = useState(true),
    [failure, setFailure] = useState("");
  const [detailsId, setDetailsId] = useState("");
  const [editing, setEditing] = useState(""),
    [time, setTime] = useState(localDateTime);
  const [now, setNow] = useState(Date.now);
  const latestRefresh = useRef(0);
  const pageSize = useResponsivePageSize(15);
  const selected = records.find((record) => record.id === detailsId);

  async function refresh() {
    const ticket = ++latestRefresh.current;
    try {
      const next = await call<OutboxRecord[]>("list_outbox");
      if (latestRefresh.current === ticket) {
        setRecords(next);
        setFailure("");
      }
    } catch (error) {
      if (latestRefresh.current === ticket) setFailure(String(error));
    } finally {
      if (latestRefresh.current === ticket) setLoading(false);
    }
  }

  useEffect(() => {
    void refresh();
    const timer = setInterval(() => void refresh(), 10000);
    return () => {
      latestRefresh.current++;
      clearInterval(timer);
    };
  }, []);

  useEffect(() => {
    if (
      !records.some(
        (record) => record.status === "scheduled" && record.sendKind === "undo",
      )
    )
      return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [records]);

  useEffect(() => {
    if (detailsId && !records.some((record) => record.id === detailsId)) {
      setDetailsId("");
      setEditing("");
    }
  }, [detailsId, records]);

  function statusText(record: OutboxRecord) {
    if (record.status === "scheduled" && record.sendKind === "undo")
      return t("outbox.waitingSendS", {
        value0: Math.max(
          0,
          Math.ceil((Date.parse(record.scheduledAt || "") - now) / 1000),
        ),
      });
    return labels[record.status];
  }

  function statusGlyph(record: OutboxRecord) {
    if (["scheduled", "overdue", "paused", "cancelled"].includes(record.status))
      return <Clock3 size={14} aria-hidden="true" />;
    if (record.status === "sent")
      return <CheckCircle2 size={14} aria-hidden="true" />;
    if (record.status === "sending")
      return (
        <LoaderCircle size={14} className="animate-spin" aria-hidden="true" />
      );
    return <AlertCircle size={14} aria-hidden="true" />;
  }

  function copyText(record: OutboxRecord) {
    if (record.status !== "sent") return "";
    if (record.serverCopy)
      return (
        uploadLabels[record.serverCopy.status] ||
        t("outbox.saveStatusNeedsVerification")
      );
    return record.archived ? t("outbox.localSentCopySaved") : "";
  }

  async function sendNow(record: OutboxRecord) {
    setBusy(record.id);
    try {
      await call("send_queued_now", { id: record.id });
      dismissSendUndoToast(record.id);
      await refresh();
      toast.success(t("outbox.handedSendQueueSend"));
    } catch (error) {
      toast.error(String(error));
      await refresh();
    } finally {
      setBusy("");
    }
  }

  async function cancel(record: OutboxRecord) {
    setBusy(record.id);
    try {
      const draft = await call<Compose>("cancel_schedule", { id: record.id });
      dismissSendUndoToast(record.id);
      await refresh();
      toast.success(t("outbox.undo.scheduleCanceledBodyAttachments"));
      setDetailsId("");
      setEditing("");
      onDraft(draft);
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy("");
    }
  }

  async function reschedule(id: string, selectedTime = time) {
    let scheduledAt: string;
    try {
      scheduledAt = scheduledIso(selectedTime);
    } catch (error) {
      toast.error(String(error));
      return;
    }
    setBusy(id);
    try {
      await call("reschedule_mail", { id, scheduledAt });
      setEditing("");
      await refresh();
      toast.success(t("outbox.scheduledTimeUpdated"));
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy("");
    }
  }

  async function retry(record: OutboxRecord) {
    const uncertain = record.status === "uncertain";
    if (
      uncertain &&
      !(await askConfirmation({
        title: t("outbox.prepareResendUnconfirmedMessage"),
        description: t("outbox.messageArrivedServerSent"),
        action: t("outbox.createResendDraft"),
      }))
    )
      return;
    setBusy(record.id);
    try {
      const draft = await call<Compose>("retry_outbox", {
        id: record.id,
        confirmDuplicate: uncertain,
      });
      setDetailsId("");
      onDraft(draft);
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy("");
    }
  }

  async function archive(record: OutboxRecord) {
    setBusy(record.id);
    try {
      await call("archive_outbox", { id: record.id });
      await refresh();
      toast.success(t("outbox.localSentArchiveRestored"));
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy("");
    }
  }

  async function upload(record: OutboxRecord, action: string) {
    setBusy(record.id);
    try {
      await call("sent_upload_action", { id: record.id, action });
      await refresh();
      toast.success(
        action === "verify"
          ? t("outbox.readVerificationQueuedNo")
          : t("outbox.copySavingQueuedMessage"),
      );
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy("");
    }
  }

  const rows = records.map((record) => {
    const copy = copyText(record);
    return {
      id: record.id,
      status: (
        <span
          className={`outbox-status ${record.status}`}
          title={statusText(record)}
        >
          {statusGlyph(record)}
          <span className="truncate">{statusText(record)}</span>
        </span>
      ),
      task: (
        <TaskCellText
          text={record.draft.subject || t("outbox.noSubject")}
          detail={record.draft.subject || t("outbox.noSubject")}
        />
      ),
      recipient:
        record.draft.to || record.draft.cc || record.draft.bcc ? (
          <OutboxRecipientCell record={record} />
        ) : (
          ""
        ),
      scheduled:
        record.scheduledAt && record.sendKind !== "undo"
          ? displayTime(record.scheduledAt)
          : "",
      time: record.updatedAt
        ? displayTime(record.updatedAt)
        : t("outbox.earlierSendHistory"),
      copy: copy ? (
        <TaskCellText text={copy} detail={record.serverCopy?.error || copy} />
      ) : (
        ""
      ),
      actions: (
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="h-7 px-2 text-xs"
          aria-label={t("outbox.viewDetails", {
            value0: record.draft.subject || t("outbox.message.noSubject"),
          })}
          onClick={() => {
            setDetailsId(record.id);
            setEditing("");
          }}
        >
          <Eye size={13} aria-hidden="true" />
          {t("outbox.details")}
        </Button>
      ),
    };
  });

  const empty = failure
    ? t("common.readFailed")
    : t("outbox.reviewSendResultsFailed");

  return (
    <section className="workspace-panel">
      <div className="panel-heading">
        <div className="page-title-row">
          <SidebarTrigger
            title={t("app.toggleSidebar")}
            aria-label={t("app.toggleSidebar")}
          />
          <h1>{t("outbox.sendHistory")}</h1>
        </div>
        <TaskRefreshButton
          variant="outline"
          label={t("common.refresh")}
          onRefresh={refresh}
        />
      </div>
      {failure && records.length > 0 && (
        <p className="form-error" role="alert">
          {failure}
        </p>
      )}
      {!loading && records.length === 0 ? (
        <Empty className="min-h-[260px] rounded-xl border bg-card">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              {failure ? <AlertCircle /> : <History />}
            </EmptyMedia>
            <EmptyTitle>
              {failure ? t("common.readFailed") : t("outbox.noSendHistoryYet")}
            </EmptyTitle>
            <EmptyDescription>{failure || empty}</EmptyDescription>
          </EmptyHeader>
          {failure && (
            <EmptyContent>
              <Button
                variant="outline"
                size="sm"
                onClick={() => void refresh()}
              >
                {t("common.retry")}
              </Button>
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <TaskDataTable
          label={t("outbox.sendHistory")}
          rows={rows}
          columnWidths={{ status: 12 }}
          empty={empty}
          loadingLabel={loading ? t("outbox.loadingSendHistory") : undefined}
          pageSize={pageSize}
          fields={[
            "status",
            "task",
            "recipient",
            "scheduled",
            "time",
            "copy",
            "actions",
          ]}
        />
      )}
      <Dialog
        open={!!selected}
        onOpenChange={(open) => {
          if (!open) {
            setDetailsId("");
            setEditing("");
          }
        }}
      >
        <DialogContent className="outbox-details-dialog">
          {selected && (
            <>
              <DialogHeader className="outbox-detail-header shrink-0 border-b px-6 py-4 pr-12">
                <DialogTitle className="break-words">
                  {selected.draft.subject || t("outbox.noSubject")}
                </DialogTitle>
                <DialogDescription className="outbox-detail-description">
                  <span
                    className={`outbox-status tabular-nums ${selected.status}`}
                    title={statusText(selected)}
                  >
                    {statusGlyph(selected)}
                    <span>{statusText(selected)}</span>
                  </span>
                </DialogDescription>
              </DialogHeader>
              <ScrollArea fade="vertical" className="min-h-0 flex-1">
                <div className="flex flex-col gap-5 px-6 py-4">
                  <dl className="outbox-detail-meta">
                    <div className="outbox-detail-address-field">
                      <dt>
                        {t("outbox.recipient")}
                        {!!selected.draft.to && (
                          <span className="outbox-detail-address-count">
                            {
                              addressTokens(selected.draft.to).filter(Boolean)
                                .length
                            }
                          </span>
                        )}
                      </dt>
                      <dd>
                        {selected.draft.to ? (
                          <OutboxAddressList value={selected.draft.to} />
                        ) : (
                          "—"
                        )}
                      </dd>
                    </div>
                    {!!selected.draft.cc?.trim() && (
                      <div className="outbox-detail-address-field">
                        <dt>
                          {t("mail.field.cc")}
                          <span className="outbox-detail-address-count">
                            {
                              addressTokens(selected.draft.cc).filter(Boolean)
                                .length
                            }
                          </span>
                        </dt>
                        <dd>
                          <OutboxAddressList value={selected.draft.cc} />
                        </dd>
                      </div>
                    )}
                    {!!selected.draft.bcc?.trim() && (
                      <div className="outbox-detail-address-field">
                        <dt>
                          {t("compose.bcc")}
                          <span className="outbox-detail-address-count">
                            {
                              addressTokens(selected.draft.bcc).filter(Boolean)
                                .length
                            }
                          </span>
                        </dt>
                        <dd>
                          <OutboxAddressList value={selected.draft.bcc} />
                        </dd>
                      </div>
                    )}
                    {selected.scheduledAt && selected.sendKind !== "undo" && (
                      <div>
                        <dt>{t("outbox.scheduledTime")}</dt>
                        <dd>{displayTime(selected.scheduledAt)}</dd>
                      </div>
                    )}
                    <div
                      className={
                        selected.scheduledAt && selected.sendKind !== "undo"
                          ? undefined
                          : "outbox-detail-time-only"
                      }
                    >
                      <dt>{t("common.time")}</dt>
                      <dd>
                        {selected.updatedAt
                          ? displayTime(selected.updatedAt)
                          : t("outbox.earlierSendHistory")}
                      </dd>
                    </div>
                  </dl>
                  <div className="outbox-detail-content">
                    {selected.status === "uncertain" && (
                      <div className="outbox-detail-result is-attention">
                        <AlertCircle aria-hidden="true" />
                        <p>{t("outbox.sendNotConfirmedMessage")}</p>
                      </div>
                    )}
                    {selected.status === "sent" && (
                      <div className="outbox-detail-result is-sent">
                        <CheckCircle2 aria-hidden="true" />
                        <div>
                          <p>{t("outbox.outgoingServerAcceptedMessage")}</p>
                          <span>
                            {selected.archived
                              ? t("outbox.localSentCopySaved")
                              : t("outbox.localCopyNotYet")}
                          </span>
                        </div>
                      </div>
                    )}
                    {selected.error && selected.status !== "sent" && (
                      <div className="outbox-detail-result is-error">
                        <AlertCircle aria-hidden="true" />
                        <p>{selected.error}</p>
                      </div>
                    )}
                    {selected.status === "sent" && selected.serverCopy && (
                      <div className="outbox-detail-copy">
                        <div className="outbox-detail-copy-heading">
                          <span>{t("outbox.serverCopy")}</span>
                          <Badge variant="secondary">
                            {uploadLabels[selected.serverCopy.status] ||
                              t("outbox.saveStatusNeedsVerification")}
                          </Badge>
                        </div>
                        {selected.serverCopy.target && (
                          <p className="outbox-detail-copy-note">
                            {t("outbox.serverFolder")}
                            {selected.serverCopy.targetLabel ||
                              selected.serverCopy.target}
                          </p>
                        )}
                        {selected.serverCopy.error && (
                          <Popover>
                            <PopoverTrigger asChild>
                              <Button
                                variant="outline"
                                size="xs"
                                className="self-start"
                              >
                                {t("outbox.technicalDetails")}
                              </Button>
                            </PopoverTrigger>
                            <PopoverContent
                              align="start"
                              className="max-h-48 overflow-auto text-xs break-words select-text"
                            >
                              {selected.serverCopy.error}
                            </PopoverContent>
                          </Popover>
                        )}
                        {selected.serverCopy.origin === "existing" && (
                          <p className="outbox-detail-copy-note">
                            {t("outbox.identicalCopyExistsServer")}
                          </p>
                        )}
                        {selected.serverCopy.origin === "smtpReported" && (
                          <p className="outbox-detail-copy-note">
                            {selected.serverCopy.status === "completed"
                              ? t("outbox.serverReportedSmtpSaved")
                              : ["checking", "verifying"].includes(
                                    selected.serverCopy.status,
                                  )
                                ? t("outbox.serverReportedSmtpSavedCopy")
                                : t("outbox.serverReportedSmtpSavedCopyBut")}
                          </p>
                        )}
                        {selected.serverCopy.status === "uncertain" && (
                          <p className="outbox-detail-copy-note">
                            {t("outbox.smtpSendingSucceededCopy")}
                          </p>
                        )}
                      </div>
                    )}
                    {selected.status === "sent" && selected.error && (
                      <div className="outbox-detail-result is-error">
                        <AlertCircle aria-hidden="true" />
                        <p>{selected.error}</p>
                      </div>
                    )}
                    {selected.status === "scheduled" &&
                      selected.sendKind === "undo" && (
                        <div className="outbox-detail-pending">
                          <Progress
                            value={Math.min(
                              100,
                              Math.max(
                                0,
                                100 -
                                  (Date.parse(selected.scheduledAt || "") -
                                    now) /
                                    80,
                              ),
                            )}
                            aria-label={t("outbox.sendDelayProgress")}
                          />
                          <p className="tabular-nums">{statusText(selected)}</p>
                        </div>
                      )}
                  </div>
                  {editing === selected.id && (
                    <SchedulePicker
                      value={time}
                      onChange={setTime}
                      onConfirm={(next) => void reschedule(selected.id, next)}
                      onCancel={() => setEditing("")}
                      busy={!!busy}
                    />
                  )}
                </div>
              </ScrollArea>
              <DialogFooter className="outbox-detail-footer shrink-0 border-t px-6 py-4">
                <div className="outbox-actions">
                  {selected.status === "scheduled" &&
                    selected.sendKind === "undo" && (
                      <>
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={!!busy}
                          onClick={() => void cancel(selected)}
                        >
                          {t("outbox.cancelEdit")}
                        </Button>
                        <Button
                          size="sm"
                          disabled={!!busy}
                          onClick={() => void sendNow(selected)}
                        >
                          {t("outbox.send")}
                        </Button>
                      </>
                    )}
                  {selected.status === "sent" &&
                    selected.serverCopyAvailable &&
                    !selected.serverCopy && (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={!!busy}
                        onClick={() => void upload(selected, "queue")}
                      >
                        {t("outbox.saveServerSentFolder")}
                      </Button>
                    )}
                  {selected.status === "sent" &&
                    selected.serverCopy?.status === "blocked" &&
                    selected.serverCopy.origin !== "smtpReported" && (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={!!busy}
                        onClick={() => void upload(selected, "retry")}
                      >
                        {t("outbox.retrySavingCopy")}
                      </Button>
                    )}
                  {selected.status === "sent" &&
                    (["uncertain", "confirmed"].includes(
                      selected.serverCopy?.status || "",
                    ) ||
                      (selected.serverCopy?.status === "blocked" &&
                        !!selected.serverCopy.target &&
                        selected.serverCopy.validity > 0)) && (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={!!busy}
                        onClick={() => void upload(selected, "verify")}
                      >
                        {t("outbox.verifyCopyRead")}
                      </Button>
                    )}
                  {["scheduled", "overdue", "paused"].includes(
                    selected.status,
                  ) &&
                    selected.sendKind !== "undo" && (
                      <>
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={!!busy}
                          onClick={() => {
                            setEditing(selected.id);
                            setTime(
                              localDateTime(
                                new Date(
                                  Math.max(
                                    Date.now() + 3600000,
                                    new Date(
                                      selected.scheduledAt || "",
                                    ).getTime() || 0,
                                  ),
                                ),
                              ),
                            );
                          }}
                        >
                          {t("outbox.changeTime")}
                        </Button>
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={!!busy}
                          onClick={() => void cancel(selected)}
                        >
                          {t("outbox.cancelScheduleEdit")}
                        </Button>
                      </>
                    )}
                  {(selected.status === "failed" ||
                    selected.status === "uncertain") && (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={!!busy}
                      onClick={() => void retry(selected)}
                    >
                      {busy === selected.id
                        ? t("outbox.preparing")
                        : t("outbox.editPrepareResend")}
                    </Button>
                  )}
                  {selected.status === "sent" && (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={!!busy}
                      onClick={() => void retry(selected)}
                    >
                      {t("outbox.editMessageNew")}
                    </Button>
                  )}
                  {selected.status === "sent" && !selected.archived && (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={!!busy}
                      onClick={() => void archive(selected)}
                    >
                      {t("outbox.restoreLocalCopy")}
                    </Button>
                  )}
                </div>
              </DialogFooter>
            </>
          )}
        </DialogContent>
      </Dialog>
      {confirmationDialog}
    </section>
  );
}
