import { queueSendWithUndo } from "@/lib/send-undo-toast";
import type { WorkItem } from "@/lib/workbench";
import { t } from "@/lib/i18n";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ComponentProps,
  type RefObject,
} from "react";
import {
  ArrowDown,
  ArrowDownToLine,
  MoreHorizontal,
  Reply,
  ReplyAll,
  Send,
  SquarePen,
  Star,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "./ui/button";
import { Card } from "./ui/card";
import { Badge } from "./ui/badge";
import { ScrollArea } from "./ui/scroll-area";
import { Textarea } from "./ui/textarea";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";
import { MailBodySkeleton } from "./mail-skeleton";
import { Alert, AlertTitle, AlertDescription } from "./ui/alert";
import { TranslatableMailBody } from "./translatable-mail-body";
import { MailSummaryLayer } from "./mail-summary";
import { MailAttachmentNotice, MailAttachments } from "./mail-attachments";
import { OpenPgpBanner, OpenPgpIndicator } from "./openpgp-banner";
import { MailStorageStatus } from "./mail-storage-status";
import { SenderIdentity } from "./contact-address";
import { RecipientAddressSummary } from "./mail-recipients";
import { call, newDraft } from "../lib/api";
import {
  displayAddresses,
  parseAddresses,
  replyRecipients,
} from "../lib/addresses";
import { mailTime, replyHeaders } from "../lib/conversations";
import { senderName } from "../lib/providers";
import type { Account, Address, Compose, Detail, Mail } from "../lib/types";

function ParseWarnings({ mail }: { mail: Mail }) {
  if (!mail.parseWarnings?.length) return null;
  return (
    <Alert className="mb-4">
      <AlertTitle>
        {t("reader.conversation.contentMessageEncodingErrors")}
      </AlertTitle>
      <AlertDescription>
        {mail.savedLocally !== false
          ? t("reader.conversation.completeOriginalSavedContent")
          : t("reader.conversation.serverOriginalUnchangedContent")}
        {mail.parseWarnings.map((warning, index) => (
          <p key={index}>{warning}</p>
        ))}
      </AlertDescription>
    </Alert>
  );
}

function TurnRecipients({
  to,
  cc,
  bcc,
  onComposeAddress,
  onAddContact,
}: {
  to: string;
  cc: string;
  bcc: string;
  onComposeAddress?: (address: Address) => void;
  onAddContact?: (address: Address) => void;
}) {
  if (!to && !cc && !bcc) return null;
  return (
    <dl className="turn-recipient-fields">
      {to && (
        <>
          <dt>{t("common.to")}</dt>
          <dd>
            <RecipientAddressSummary
              value={to}
              onComposeAddress={onComposeAddress}
              onAddContact={onAddContact}
            />
          </dd>
        </>
      )}
      {cc && (
        <>
          <dt>{t("common.cc")}</dt>
          <dd>
            <RecipientAddressSummary
              value={cc}
              onComposeAddress={onComposeAddress}
              onAddContact={onAddContact}
            />
          </dd>
        </>
      )}
      {bcc && (
        <>
          <dt>{t("common.bcc")}</dt>
          <dd>
            <RecipientAddressSummary
              value={bcc}
              onComposeAddress={onComposeAddress}
              onAddContact={onAddContact}
            />
          </dd>
        </>
      )}
    </dl>
  );
}

function Turn({
  mail,
  selected,
  own,
  demo,
  onReply,
  onReedit,
  onExport,
  onAttachment,
  onAttachmentPreview,
  onAction,
  onLink,
  onComposeAddress,
  onAddContact,
  onLoaded,
  translationActions,
  subjectContainer,
  onAddWorkItem,
}: {
  mail: Mail;
  selected: Detail | null;
  own: boolean;
  demo: boolean;
  onReply: (detail: Detail, forward?: boolean, all?: boolean) => void;
  onReedit: (detail: Detail) => void;
  onExport: (mail: Mail) => void;
  onAttachment: (mail: Mail, index: number, name: string) => Promise<void>;
  onAttachmentPreview?: (
    mail: Mail,
    index: number,
    name: string,
  ) => Promise<void>;
  onAction: (mail: Mail, action: string, value: string) => void;
  onLink: (href: string) => void;
  onComposeAddress?: (address: Address) => void;
  onAddContact?: (address: Address) => void;
  onLoaded: (detail: Detail) => void;
  translationActions: HTMLElement | null;
  subjectContainer?: HTMLElement | null;
  onAddWorkItem?: (item: WorkItem) => void;
}) {
  const [localActions, setLocalActions] = useState<HTMLDivElement | null>(null);
  const [detail, setDetail] = useState<Detail | null>(selected);
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  const senderOnBehalfOf =
    detail?.mail.senderOnBehalfOf || mail.senderOnBehalfOf;
  useEffect(() => {
    let live = true;
    setError("");
    if (selected) {
      setDetail(selected);
      onLoaded(selected);
    } else
      void call<Detail>("mail_detail", { id: mail.id })
        .then((d) => {
          if (live) {
            setDetail(d);
            onLoaded(d);
          }
        })
        .catch((e) => {
          if (live) setError(String(e));
        });
    return () => {
      live = false;
    };
  }, [
    mail.id,
    mail.hash,
    selected?.mail.id,
    selected?.mail.hash,
    retry,
    onLoaded,
  ]);
  return (
    <article
      className={`conversation-turn ${own ? "outgoing" : "incoming"}`}
      data-mail-id={mail.id}
      aria-label={t("common.value", {
        value0: own
          ? t("reader.conversation.messagesISent")
          : t("reader.conversation.messagesReceived"),
        value1: mail.subject,
      })}
    >
      <div className="turn-byline">
        <span className="sender-avatar" aria-hidden="true">
          {own
            ? t("reader.conversation.me")
            : senderName(mail.sender).slice(0, 1)}
        </span>
        <div className="turn-sender">
          <SenderIdentity
            sender={mail.sender}
            displayName={own ? t("reader.conversation.me") : undefined}
            onComposeAddress={onComposeAddress}
            onAddContact={onAddContact}
          />
          {senderOnBehalfOf && (
            <span className="turn-sender-via" title={senderOnBehalfOf}>
              {t("reader.sentBehalf", {
                value0: senderOnBehalfOf,
              })}
            </span>
          )}
        </div>
        <time dateTime={mail.date}>{mailTime(mail.date)}</time>
        {detail && (
          <OpenPgpIndicator
            mailId={mail.id}
            pgp={detail.pgp}
            attachments={detail.attachments}
            onReload={() => setRetry((n) => n + 1)}
          />
        )}
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={t("reader.conversation.messageActions", {
                value0: mail.subject,
              })}
            >
              <MoreHorizontal size={15} />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuGroup>
              <DropdownMenuItem
                disabled={!detail}
                onClick={() => detail && onReply(detail)}
              >
                <Reply size={14} />
                {t("reader.conversation.replyMessage")}
              </DropdownMenuItem>
              <DropdownMenuItem
                disabled={!detail}
                onClick={() => detail && onReply(detail, false, true)}
              >
                <ReplyAll size={14} />
                {t("common.reply")}
              </DropdownMenuItem>
              <DropdownMenuItem
                disabled={!detail}
                onClick={() => detail && onReply(detail, true)}
              >
                <Send size={14} />
                {t("reader.forward")}
              </DropdownMenuItem>
              {own && (
                <DropdownMenuItem
                  disabled={!detail}
                  onClick={() => detail && onReedit(detail)}
                >
                  <SquarePen size={14} />
                  {t("reader.conversation.editNewMessage")}
                </DropdownMenuItem>
              )}
              <DropdownMenuSeparator />
              {mail.savedLocally === false && (
                <DropdownMenuItem onClick={() => onAction(mail, "save", "")}>
                  <ArrowDownToLine />
                  {t("archive.saveCompleteMessageLocally")}
                </DropdownMenuItem>
              )}
              <DropdownMenuItem onClick={() => onExport(mail)}>
                <ArrowDownToLine size={14} />
                {t("reader.conversation.exportOriginalMessage")}
              </DropdownMenuItem>
              <DropdownMenuItem
                onClick={() => onAction(mail, "star", String(!mail.starred))}
              >
                <Star size={14} />
                {mail.starred ? t("reader.unstar") : t("reader.star")}
              </DropdownMenuItem>
              <DropdownMenuItem
                variant="destructive"
                onClick={() => onAction(mail, "trash", String(!mail.trashed))}
              >
                <Trash2 size={14} />
                {mail.trashed
                  ? t("reader.conversation.restoreMessage")
                  : t("mail.folder.moveLocalTrash")}
              </DropdownMenuItem>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
        {!selected && <div className="shrink-0" ref={setLocalActions} />}
      </div>
      <Card className={`conversation-bubble ${detail?.html ? "has-html" : ""}`}>
        <TurnRecipients
          to={displayAddresses(detail?.to, mail.recipients)}
          cc={displayAddresses(detail?.cc, mail.cc)}
          bcc={displayAddresses(detail?.bcc)}
          onComposeAddress={onComposeAddress}
          onAddContact={onAddContact}
        />
        {detail && <ParseWarnings mail={detail.mail} />}
        <MailAttachmentNotice
          reported={
            !!detail?.mail.hasAttachments && !detail?.attachments.length
          }
        />
        {!detail ? (
          error ? (
            <div role="alert" className="turn-error">
              {t("reader.loadBodyFailed")}
              <Button
                variant="outline"
                size="sm"
                onClick={() => setRetry((n) => n + 1)}
              >
                {t("common.reload")}
              </Button>
            </div>
          ) : (
            <MailBodySkeleton />
          )
        ) : (
          <>
            <OpenPgpBanner
              mailId={mail.id}
              pgp={detail.pgp}
              attachments={detail.attachments}
              onReload={() => setRetry((n) => n + 1)}
            />
            <TranslatableMailBody
              key={`${mail.id}:${mail.hash}:${detail.pgp?.encryptionState ?? ""}`}
              mailId={mail.id}
              mailDate={mail.date}
              subject={detail.mail.subject}
              subjectContainer={selected ? subjectContainer : null}
              onAddWorkItem={onAddWorkItem}
              html={detail.html}
              body={detail.mail.body}
              encrypted={!!detail.pgp?.encrypted}
              title={t("reader.conversation.messageBody", { value0: mail.id })}
              actionsContainer={selected ? translationActions : localActions}
              onOpenLink={onLink}
            />
          </>
        )}
        <MailAttachments
          mailId={mail.id}
          demo={demo}
          attachments={detail?.attachments || []}
          onPreview={
            onAttachmentPreview
              ? (index, name) => onAttachmentPreview(mail, index, name)
              : undefined
          }
          onDownload={(index, name) => onAttachment(mail, index, name)}
        />
        <div className="turn-footer">
          <MailStorageStatus savedLocally={mail.savedLocally} demo={demo} />
          {mail.starred && <Star size={12} className="star-on" />}
        </div>
      </Card>
    </article>
  );
}

function QuickReply({
  target,
  accounts,
  onEdit,
  onSent,
  onEditing,
}: {
  target: Detail;
  accounts: Account[];
  onEdit: (draft: Compose) => void;
  onSent: () => void;
  onEditing: (value: boolean) => void;
}) {
  const account = accounts.find(
    (a) => a.id === target.mail.accountId && a.enabled,
  );
  const [draft, setDraft] = useState<Compose | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState(false);
  const [ready, setReady] = useState(false);
  const [sending, setSending] = useState(false);
  const persisted = useRef(false);
  const submitting = useRef(false);
  const saveTimer = useRef<ReturnType<typeof setTimeout>>(null);
  const savingDraft = useRef<Promise<unknown>>(Promise.resolve());
  const latest = useRef(draft);
  latest.current = draft;
  useEffect(() => {
    let live = true;
    setReady(false);
    setDraft(null);
    if (!account) return;
    const recipients = replyRecipients(
      target,
      [target.mail.accountEmail, ...accounts.map((a) => a.email)],
      false,
      account.email,
    );
    void call<Compose[]>("list_drafts")
      .then((list) => {
        if (!live) return;
        const existing = list.find(
          (d) =>
            d.replyAnchorId === target.mail.id && d.accountId === account.id,
        );
        persisted.current = !!existing;
        setDraft(
          existing || {
            ...newDraft(account.id),
            format: "plain",
            replyAnchorId: target.mail.id,
            ...replyHeaders(target.mail),
            ...recipients,
            subject: `Re: ${target.mail.subject.replace(/^(Re|Fwd):\s*/i, "")}`,
          },
        );
        setReady(true);
      })
      .catch((e) => {
        if (live)
          toast.error(
            t("reader.conversation.loadReplyDraftFailed", { value0: e }),
          );
      });
    return () => {
      live = false;
    };
  }, [target.mail.id, account?.id]);
  useEffect(() => {
    if (
      !ready ||
      !draft ||
      sending ||
      (!draft.body.trim() && !persisted.current)
    )
      return;
    setSaving(true);
    setSaveError(false);
    const timer = setTimeout(() => {
      savingDraft.current = savingDraft.current
        .then(() => call("save_draft", { draft }))
        .then(() => setSaving(false))
        .catch((e) => {
          setSaving(false);
          setSaveError(true);
          toast.error(t("reader.conversation.saveDraftFailed", { value0: e }));
        });
    }, 600);
    saveTimer.current = timer;
    return () => clearTimeout(timer);
  }, [draft, ready, sending]);
  // Flush the latest body on navigation; draft identity is per reply target.
  useEffect(
    () => () => {
      const current = latest.current;
      if (
        !submitting.current &&
        current &&
        (current.body.trim() || persisted.current)
      )
        void savingDraft.current
          .then(() => call("save_draft", { draft: current }))
          .catch((e) =>
            toast.error(
              t("reader.conversation.saveDraftFailed", { value0: e }),
            ),
          );
    },
    [],
  );
  useEffect(() => {
    onEditing(
      !!draft &&
        (!!draft.body.trim() || !!draft.html || !!draft.attachments.length),
    );
    return () => onEditing(false);
  }, [draft?.body, draft?.html, draft?.attachments.length, onEditing]);
  async function send() {
    if (!draft || !draft.body.trim() || submitting.current) return;
    submitting.current = true;
    if (saveTimer.current !== null) clearTimeout(saveTimer.current);
    setSending(true);
    try {
      await savingDraft.current;
      await call("save_draft", { draft });
      await queueSendWithUndo(draft, onSent);
      // A new draft ID prevents a subsequent reply reusing a completed send.
      latest.current = null;
      persisted.current = false;
      setDraft({
        ...newDraft(draft.accountId),
        format: "plain",
        replyAnchorId: target.mail.id,
        ...replyHeaders(target.mail),
        to: draft.to,
        cc: draft.cc,
        subject: draft.subject,
      });
      onSent();
    } catch (e) {
      toast.error(String(e), { duration: 10000 });
    } finally {
      submitting.current = false;
      setSending(false);
    }
  }
  const complex =
    !!draft &&
    (!!draft.html ||
      !!draft.deliveryHtml ||
      !!draft.attachments.length ||
      !!draft.forwardFiles?.length ||
      !!draft.forwardSource ||
      !!draft.quote?.included ||
      (draft.format && draft.format !== "plain"));
  if (complex)
    return (
      <div className="conversation-reply quick-rich-draft">
        <span>{t("reader.conversation.existingReplyDraftOriginal")}</span>
        <Button
          size="sm"
          disabled={sending}
          onClick={() => {
            latest.current = null;
            onEdit(draft);
          }}
        >
          <SquarePen size={14} />
          {t("reader.conversation.continueEditingReply")}
        </Button>
      </div>
    );
  return (
    <div className="conversation-reply">
      {account ? (
        <>
          <div className="quick-reply-heading">
            <span title={draft?.to || senderName(target.mail.sender)}>
              {t("reader.conversation.reply")}{" "}
              <strong>{draft?.to || senderName(target.mail.sender)}</strong>
            </span>
            <Button
              variant="ghost"
              size="sm"
              disabled={!ready || sending}
              onClick={() => {
                if (draft) {
                  latest.current = null;
                  onEdit(draft);
                }
              }}
            >
              <SquarePen size={14} />
              {t("reader.conversation.fullEditor")}
            </Button>
          </div>
          <Textarea
            aria-label={t("reader.conversation.replyBody")}
            placeholder={t("reader.conversation.writeReply")}
            value={draft?.body || ""}
            disabled={!ready || sending}
            onChange={(e) => {
              persisted.current = true;
              setDraft((d) =>
                d
                  ? {
                      ...d,
                      body: e.target.value,
                      deliveryBody: undefined,
                      deliveryHtml: undefined,
                    }
                  : d,
              );
            }}
          />
          <div className="quick-reply-actions">
            <span>
              {sending
                ? t("reader.conversation.sending")
                : saving
                  ? t("compose.savingDraft")
                  : saveError
                    ? t("compose.draft.saveFailed")
                    : draft?.body.trim()
                      ? t("compose.draftSaved")
                      : t("reader.conversation.sendEmail")}
            </span>
            <Button
              size="sm"
              disabled={
                !ready || !draft?.body.trim() || !draft.to.trim() || sending
              }
              onClick={() => void send()}
            >
              <Send size={14} />
              {t("reader.conversation.sendReply")}
            </Button>
          </div>
        </>
      ) : (
        <span>{t("reader.conversation.originalAccountPausedRemoved")}</span>
      )}
    </div>
  );
}

export function ConversationReader({
  selected,
  singleMessage = false,
  revision,
  accounts,
  demo,
  scrollRef,
  translationActions,
  subjectContainer,
  onAddWorkItem,
  editorOpen,
  onReply,
  onReedit,
  onEdit,
  onSent,
  onExport,
  onAttachment,
  onAttachmentPreview,
  onAction,
  onLink,
  onComposeAddress,
  onAddContact,
  onReloadDetail,
}: {
  selected: Detail;
  singleMessage?: boolean;
  revision?: number;
  accounts: Account[];
  demo: boolean;
  editorOpen: boolean;
  scrollRef: RefObject<HTMLDivElement | null>;
  translationActions: HTMLElement | null;
  subjectContainer?: HTMLElement | null;
  onAddWorkItem?: (item: WorkItem) => void;
  onReply: (detail: Detail, forward?: boolean, all?: boolean) => void;
  onReedit: (detail: Detail) => void;
  onEdit: (draft: Compose) => void;
  onSent: () => void;
  onExport: (mail: Mail) => void;
  onAttachment: (mail: Mail, index: number, name: string) => Promise<void>;
  onAttachmentPreview?: (
    mail: Mail,
    index: number,
    name: string,
  ) => Promise<void>;
  onAction: (mail: Mail, action: string, value: string) => void;
  onLink: (href: string) => void;
  onComposeAddress?: (address: Address) => void;
  onAddContact?: (address: Address) => void;
  onReloadDetail?: () => void;
}) {
  const [messages, setMessages] = useState<Mail[]>([selected.mail]);
  const [details, setDetails] = useState<Record<string, Detail>>({
    [selected.mail.id]: selected,
  });
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  const [newBelow, setNewBelow] = useState(false);
  const [replying, setReplying] = useState(false);
  const replyTarget = useRef("");
  const stream = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  const newest = useRef("");
  const anchoring = useRef(true);
  const automaticScrollTop = useRef(0);
  const loaded = useCallback(
    (detail: Detail) =>
      setDetails((d) =>
        d[detail.mail.id] === detail ? d : { ...d, [detail.mail.id]: detail },
      ),
    [],
  );
  const bottom = useCallback(() => {
    const scroll = scrollRef.current;
    if (scroll) scroll.scrollTo(0, scroll.scrollHeight);
    anchoring.current = false;
    automaticScrollTop.current = scroll?.scrollTop || 0;
    pinned.current = true;
    setNewBelow(false);
  }, [scrollRef]);
  useEffect(() => {
    let live = true;
    if (singleMessage) return;
    void call<Mail[]>("mail_conversation", { id: selected.mail.id })
      .then((list) => {
        if (!live) return;
        setMessages(list);
        setError("");
        if (
          newest.current &&
          newest.current !== list.at(-1)?.id &&
          !pinned.current
        )
          setNewBelow(true);
        newest.current = list.at(-1)?.id || "";
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [selected.mail.id, revision, retry, singleMessage]);
  useEffect(() => {
    const scroll = scrollRef.current,
      content = stream.current;
    if (!scroll || !content) return;
    const root = scroll.closest('[data-slot="scroll-area"]')!;
    const changed = () => {
      if (anchoring.current) {
        const turn = [
          ...content.querySelectorAll<HTMLElement>("[data-mail-id]"),
        ].find((element) => element.dataset.mailId === selected.mail.id);
        if (!turn) return;
        // Start at the selected message's header, even when a long thread's
        // earlier bodies finish loading later. Never scroll the outer pane.
        scroll.scrollTop +=
          turn.getBoundingClientRect().top - scroll.getBoundingClientRect().top;
        pinned.current = false;
      } else if (pinned.current) scroll.scrollTo(0, scroll.scrollHeight);
      automaticScrollTop.current = scroll.scrollTop;
    };
    const scrolled = () => {
      // WebKit also emits scroll during iframe/body layout. Only explicit
      // user input releases the initial selected-message anchor.
      if (anchoring.current) return;
      if (Math.abs(scroll.scrollTop - automaticScrollTop.current) < 2) return;
      pinned.current =
        scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 96;
      if (pinned.current) setNewBelow(false);
    };
    const interact = () => {
      anchoring.current = false;
    };
    const key = (event: Event) => {
      if (
        [
          "ArrowUp",
          "ArrowDown",
          "PageUp",
          "PageDown",
          "Home",
          "End",
          " ",
        ].includes((event as KeyboardEvent).key)
      )
        interact();
    };
    let frame = 0;
    const schedule = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(changed);
    };
    const observer = new ResizeObserver(schedule);
    observer.observe(content);
    scroll.addEventListener("scroll", scrolled);
    root.addEventListener("wheel", interact, { passive: true, capture: true });
    root.addEventListener("touchstart", interact, {
      passive: true,
      capture: true,
    });
    root.addEventListener("pointerdown", interact, true);
    root.addEventListener("keydown", key, true);
    schedule();
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      scroll.removeEventListener("scroll", scrolled);
      root.removeEventListener("wheel", interact, true);
      root.removeEventListener("touchstart", interact, true);
      root.removeEventListener("pointerdown", interact, true);
      root.removeEventListener("keydown", key, true);
    };
  }, [scrollRef, messages, selected.mail.id]);
  const own = (mail: Mail) =>
    parseAddresses(mail.sender).some(
      (a) =>
        a.email.toLowerCase() === mail.accountEmail.toLowerCase() ||
        accounts.some(
          (account) => account.email.toLowerCase() === a.email.toLowerCase(),
        ),
    );
  const target =
    [...messages].reverse().find((m) => !own(m)) || messages.at(-1);
  if (!replying || !messages.some((mail) => mail.id === replyTarget.current))
    replyTarget.current = target?.id || "";
  const targetDetail = details[replyTarget.current];
  const showSingle =
    singleMessage ||
    (messages.length === 1 &&
      (selected.mail.conversationCount || 1) === 1 &&
      !selected.mail.inReplyTo?.length &&
      !selected.mail.references?.length);
  return (
    <>
      <MailSummaryLayer>
        {showSingle ? (
          <ScrollArea
            className="reader-scroll"
            type="always"
            viewportRef={scrollRef}
            viewportProps={
              {
                id: "mail-reader-content",
                "data-mail-debug-region": "",
              } as ComponentProps<"div">
            }
          >
            <div className="reader-scroll-content">
              <ParseWarnings mail={selected.mail} />
              <OpenPgpBanner
                mailId={selected.mail.id}
                pgp={selected.pgp}
                attachments={selected.attachments}
                onReload={onReloadDetail}
              />
              <MailAttachmentNotice
                reported={
                  !!selected.mail.hasAttachments && !selected.attachments.length
                }
              />
              <TranslatableMailBody
                key={`${selected.mail.id}:${selected.mail.hash}:${selected.pgp?.encryptionState ?? ""}`}
                mailId={selected.mail.id}
                mailDate={selected.mail.date}
                subject={selected.mail.subject}
                subjectContainer={subjectContainer}
                onAddWorkItem={onAddWorkItem}
                html={selected.html}
                body={selected.mail.body}
                encrypted={!!selected.pgp?.encrypted}
                actionsContainer={translationActions}
                onOpenLink={onLink}
              />
              <MailAttachments
                mailId={selected.mail.id}
                demo={demo}
                attachments={selected.attachments}
                onPreview={
                  onAttachmentPreview
                    ? (index, name) =>
                        onAttachmentPreview(selected.mail, index, name)
                    : undefined
                }
                onDownload={(index, name) =>
                  onAttachment(selected.mail, index, name)
                }
              />
            </div>
          </ScrollArea>
        ) : (
          <ScrollArea
            className="reader-scroll conversation-scroll"
            type="always"
            viewportRef={scrollRef}
            viewportProps={
              {
                id: "mail-reader-content",
                "data-mail-debug-region": "",
              } as ComponentProps<"div">
            }
          >
            <div
              className="reader-scroll-content conversation-stream"
              ref={stream}
            >
              <div className="conversation-start">
                <Badge variant="secondary">
                  {messages.length}
                  {t("reader.conversation.messagesConversation")}
                </Badge>
                <span>{t("reader.conversation.chronologicalOrder")}</span>
              </div>
              {error && (
                <div role="alert" className="turn-error">
                  {t("reader.conversation.loadConversationFailed")}
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => setRetry((n) => n + 1)}
                  >
                    {t("reader.conversation.reloadConversation")}
                  </Button>
                </div>
              )}
              {messages.map((mail) => (
                <Turn
                  key={mail.id}
                  mail={mail}
                  selected={mail.id === selected.mail.id ? selected : null}
                  own={own(mail)}
                  demo={demo}
                  onReply={onReply}
                  onReedit={onReedit}
                  onExport={onExport}
                  onAttachment={onAttachment}
                  onAttachmentPreview={onAttachmentPreview}
                  onAction={onAction}
                  onLink={onLink}
                  onComposeAddress={onComposeAddress}
                  onAddContact={onAddContact}
                  onLoaded={loaded}
                  translationActions={translationActions}
                  subjectContainer={subjectContainer}
                  onAddWorkItem={onAddWorkItem}
                />
              ))}
            </div>
          </ScrollArea>
        )}
        {!showSingle && newBelow && (
          <Button
            variant="secondary"
            size="sm"
            className="new-conversation-mail"
            onClick={bottom}
          >
            <ArrowDown size={14} />
            {t("reader.conversation.newMessagesView")}
          </Button>
        )}
      </MailSummaryLayer>
      {!showSingle && targetDetail && !editorOpen && !selected.mail.trashed && (
        <QuickReply
          key={targetDetail.mail.id}
          target={targetDetail}
          accounts={accounts}
          onEdit={onEdit}
          onSent={onSent}
          onEditing={setReplying}
        />
      )}
    </>
  );
}
