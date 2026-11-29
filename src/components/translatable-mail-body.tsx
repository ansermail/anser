import { useAiEnabled } from "@/hooks/use-ai-preference";
import { t } from "@/lib/i18n";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  EyeOff,
  Languages,
  LoaderCircle,
  RotateCcw,
  Sun,
  Moon,
} from "lucide-react";
import { useTheme } from "@/lib/theme";
import { call } from "@/lib/api";
import {
  planMailTranslation,
  subjectTranslationParts,
  translationBatches,
  translationLanguages,
  validateTranslationReply,
  type TranslationConfig,
  type TranslationPart,
} from "@/lib/mail-translation";
import type { WorkItem } from "@/lib/workbench";
import { useMailOverlayHost, useMailSummary } from "./mail-summary";
import { MailContent } from "./mail-content";
import { Button } from "./ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "./ui/tooltip";

type Plan = ReturnType<typeof planMailTranslation>;
export function TranslatableMailBody({
  html,
  body,
  onOpenLink,
  title = t("common.messageBody"),
  subject = "",
  subjectContainer,
  actionsContainer,
  mailId,
  mailDate,
  onAddWorkItem,
  encrypted = false,
}: {
  mailId?: string;
  mailDate?: string;
  onAddWorkItem?: (item: WorkItem) => void;
  actionsContainer: HTMLElement | null;
  html: string;
  body: string;
  title?: string;
  subject?: string;
  subjectContainer?: HTMLElement | null;
  onOpenLink: (href: string) => void;
  encrypted?: boolean;
}) {
  const aiEnabled = useAiEnabled();
  const overlayHost = useMailOverlayHost();
  const summary = useMailSummary(
    mailId ?? title,
    body,
    html,
    mailDate,
    onAddWorkItem,
  );
  const paragraphs = useMemo(() => body.split(/(\n\s*\n)/), [body]);
  const plain = useRef<HTMLDivElement>(null);
  const doc = useRef<Document | null>(null);
  const plan = useRef<Plan | null>(null);
  const generation = useRef(0);
  const request = useRef("");
  const [ready, setReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [shown, setShown] = useState(false);
  const [translatedSubject, setTranslatedSubject] = useState("");
  const [progress, setProgress] = useState({ done: 0, total: 0 });
  const [error, setError] = useState("");
  const [language, setLanguage] = useState("zh-CN");
  const { dark } = useTheme();
  const [originalColors, setOriginalColors] = useState(false);
  const cancel = useCallback(() => {
    generation.current++;
    if (request.current) {
      void call("cancel_translation", { requestId: request.current }).catch(
        () => {},
      );
      request.current = "";
    }
  }, []);
  const reset = useCallback(() => {
    cancel();
    plan.current?.dispose();
    plan.current = null;
    setBusy(false);
    setShown(false);
    setTranslatedSubject("");
    setError("");
    setProgress({ done: 0, total: 0 });
  }, [cancel]);
  useEffect(() => {
    if (!aiEnabled) reset();
  }, [aiEnabled, reset]);
  const documentReady = useCallback(
    (next: Document | null) => {
      reset();
      doc.current = next;
      setReady(!!next);
    },
    [reset],
  );
  useEffect(() => {
    window.addEventListener("anser-translation-config-changed", reset);
    return () => {
      window.removeEventListener("anser-translation-config-changed", reset);
      cancel();
      plan.current?.dispose();
    };
  }, [reset, cancel]);
  useEffect(() => {
    if (html) return;
    documentReady(plain.current?.ownerDocument || null);
    return () => documentReady(null);
  }, [html, body, documentReady]);
  async function translate() {
    if (!aiEnabled) return;
    reset();
    const current = generation.current;
    const active = () => generation.current === current;
    const currentDoc = doc.current;
    if (!currentDoc) return;
    setBusy(true);
    try {
      const config = await call<TranslationConfig | null>(
        "get_translation_settings",
      );
      if (!active()) return;
      if (!config)
        throw new Error(t("reader.translation.saveModelConfigurationSettings"));
      setLanguage(config.targetLanguage);
      const next = planMailTranslation(
        currentDoc,
        config.targetLanguage,
        html ? undefined : plain.current!,
      );
      plan.current = next;
      const subjectParts = subjectTranslationParts(
        subject,
        config.targetLanguage,
      );
      const allParts = [...subjectParts, ...next.parts];
      if (!allParts.length)
        throw new Error(t("reader.translation.noVisibleBodyText"));
      const total = allParts.length;
      setProgress({ done: 0, total });
      setShown(true);
      const values = new Map<string, string>();
      for (const parts of translationBatches(allParts)) {
        if (!active()) return;
        const requestId = crypto.randomUUID();
        request.current = requestId;
        const translated = await call<TranslationPart[]>(
          "translate_mail_parts",
          { requestId, revision: config.revision, parts },
        );
        if (!active()) return;
        request.current = "";
        // IPC output is text-only. Reject missing/extra ids before touching DOM.
        validateTranslationReply(parts, translated);
        for (const part of translated) values.set(part.id, part.text);
        next.apply(values);
        if (
          subjectParts.length &&
          subjectParts.every(({ id }) => values.has(id))
        )
          setTranslatedSubject(
            subjectParts
              .map(({ id }) => values.get(id))
              .join("")
              .trim(),
          );
        setProgress({ done: values.size, total });
      }
    } catch (e) {
      if (active()) setError(String(e));
    } finally {
      if (active()) {
        request.current = "";
        setBusy(false);
      }
    }
  }
  const actionLabel = busy
    ? t("reader.translation.cancelTranslation")
    : error
      ? t("reader.translation.retryTranslation")
      : shown
        ? t("reader.translation.hideTranslation")
        : t("reader.translation.translate");
  const status = busy
    ? t("reader.translation.translating", {
        value0: progress.done,
        value1: progress.total,
      })
    : error
      ? error
      : shown
        ? t("reader.translation.textSegments", {
            value0: translationLanguages[language],
            value1: progress.done,
            value2: progress.total,
          })
        : "";
  const translationOverlay = busy ? (
    <Button
      type="button"
      variant="secondary"
      className="mail-status-pill"
      data-mail-translation-state="busy"
      aria-label={`${status} · ${t("reader.translation.cancelTranslation")}`}
      onClick={() => {
        cancel();
        setBusy(false);
        setError(t("reader.translation.canceledCompletedParagraphsRemain"));
      }}
    >
      <LoaderCircle className="animate-spin" aria-hidden="true" />
      <span>{status}</span>
      <span className="mail-status-action">
        {t("reader.translation.cancelTranslation")}
      </span>
    </Button>
  ) : error ? (
    <Button
      type="button"
      variant="secondary"
      className="mail-status-pill"
      data-mail-translation-state="error"
      aria-label={`${error} · ${t("reader.translation.retryTranslation")}`}
      title={error}
      onClick={() => void translate()}
    >
      <RotateCcw aria-hidden="true" />
      <span className="mail-status-detail">{error}</span>
      <span className="mail-status-action">
        {t("reader.translation.retryTranslation")}
      </span>
    </Button>
  ) : null;
  const subjectTranslation = aiEnabled &&
    translatedSubject &&
    translatedSubject !== subject.trim() && (
      <p
        className="mail-subject-translation"
        lang={language}
        aria-label={t("reader.translation.translatedSubject")}
      >
        {translatedSubject}
      </p>
    );
  return (
    <div className="translatable-mail-body flex min-w-0 flex-col gap-3">
      {subjectContainer && subjectTranslation
        ? createPortal(subjectTranslation, subjectContainer)
        : subjectTranslation}
      {actionsContainer &&
        createPortal(
          <TooltipProvider>
            <div className="flex shrink-0 items-center gap-1">
              {html && dark && (
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={
                        originalColors
                          ? t("reader.translation.followApplicationColors")
                          : t("reader.translation.originalLightColors")
                      }
                      aria-pressed={originalColors}
                      onClick={() => setOriginalColors((value) => !value)}
                    >
                      {originalColors ? (
                        <Moon aria-hidden="true" />
                      ) : (
                        <Sun aria-hidden="true" />
                      )}
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {originalColors
                      ? t("reader.translation.followApplicationColors")
                      : t("reader.translation.originalLightColors")}
                  </TooltipContent>
                </Tooltip>
              )}
              {aiEnabled && (
                <>
                  {shown && error && !busy && (
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t("reader.translation.hideTranslation")}
                          onClick={reset}
                        >
                          <EyeOff aria-hidden="true" />
                        </Button>
                      </TooltipTrigger>
                      <TooltipContent>
                        {t("reader.translation.hideTranslation")}
                      </TooltipContent>
                    </Tooltip>
                  )}
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <span>
                        <Button
                          variant={
                            shown && !busy && !error ? "secondary" : "ghost"
                          }
                          size="icon-sm"
                          aria-label={
                            encrypted
                              ? t("reader.translation.encryptedMessagesNotSent")
                              : actionLabel
                          }
                          aria-pressed={shown}
                          disabled={!ready || encrypted}
                          onClick={() => {
                            if (encrypted) return;
                            if (busy) {
                              cancel();
                              setBusy(false);
                              setError(
                                t(
                                  "reader.translation.canceledCompletedParagraphsRemain",
                                ),
                              );
                            } else if (shown && !error) reset();
                            else void translate();
                          }}
                        >
                          {busy ? (
                            <LoaderCircle
                              aria-hidden="true"
                              className="animate-spin"
                            />
                          ) : error ? (
                            <RotateCcw aria-hidden="true" />
                          ) : (
                            <Languages aria-hidden="true" />
                          )}
                        </Button>
                      </span>
                    </TooltipTrigger>
                    <TooltipContent>
                      {encrypted
                        ? t("reader.translation.encryptedMessagesNotSent")
                        : status
                          ? `${status} · ${actionLabel}`
                          : actionLabel}
                    </TooltipContent>
                  </Tooltip>
                  {!encrypted &&
                    summary.trigger(ready && !!(body.trim() || html))}
                </>
              )}
            </div>
          </TooltipProvider>,
          actionsContainer,
        )}
      {aiEnabled && summary.overlay}
      {aiEnabled &&
        overlayHost &&
        translationOverlay &&
        createPortal(translationOverlay, overlayHost)}
      <span
        className="sr-only"
        role={error && !busy ? "alert" : "status"}
        aria-live="polite"
      >
        {error || status}
      </span>
      {html ? (
        <MailContent
          inspectable
          originalColors={originalColors}
          html={html}
          title={title}
          onOpenLink={onOpenLink}
          onDocumentReady={documentReady}
          statusOverlay={overlayHost ? null : translationOverlay}
        />
      ) : (
        <div className="relative min-w-0">
          {!overlayHost && translationOverlay && (
            <div className="mail-body-status-stack">{translationOverlay}</div>
          )}
          <div className="message-body" data-mail-debug-region="" ref={plain}>
            {paragraphs.map((text, index) =>
              index % 2 ? text : <p key={index}>{text}</p>,
            )}
          </div>
        </div>
      )}
    </div>
  );
}
