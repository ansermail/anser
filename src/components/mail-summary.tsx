import { useAiEnabled } from "@/hooks/use-ai-preference";
import { copyText } from "@/lib/clipboard";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import {
  CalendarPlus,
  Copy,
  LoaderCircle,
  Minus,
  Quote,
  Sparkles,
  X,
} from "lucide-react";
import DOMPurify from "dompurify";
import { toast } from "sonner";
import { call } from "@/lib/api";
import { t } from "@/lib/i18n";
import {
  cancelMailAi,
  mailAiConfig,
  mailAiError,
  openMailAiSettings,
  type MailSummary,
} from "@/lib/mail-ai";
import { newWorkItem, workDate, type WorkItem } from "@/lib/workbench";
import { Button } from "./ui/button";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { ScrollArea } from "./ui/scroll-area";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";

const summaries = new Map<string, MailSummary>();

const SummaryLayer = createContext<{
  host: HTMLElement | null;
  claim: (reset: () => void) => void;
} | null>(null);

export function useMailOverlayHost() {
  return useContext(SummaryLayer)?.host ?? null;
}

export function MailSummaryLayer({ children }: { children: ReactNode }) {
  const [host, setHost] = useState<HTMLDivElement | null>(null);
  const active = useRef<(() => void) | null>(null);
  const layer = useMemo(
    () => ({
      host,
      claim(reset: () => void) {
        if (active.current !== reset) active.current?.();
        active.current = reset;
      },
    }),
    [host],
  );

  return (
    <SummaryLayer.Provider value={layer}>
      <div className="reader-body-region">
        <div className="mail-summary-layer" ref={setHost} />
        {children}
      </div>
    </SummaryLayer.Provider>
  );
}

function summaryBody(body: string, html: string) {
  const safe = body.trim()
    ? null
    : DOMPurify.sanitize(html, {
        RETURN_DOM: true,
        ALLOWED_TAGS: [
          "p",
          "br",
          "div",
          "li",
          "td",
          "tr",
          "blockquote",
          "h1",
          "h2",
          "h3",
          "pre",
        ],
        ALLOWED_ATTR: [],
        FORBID_CONTENTS: ["script", "style", "head", "noscript", "template"],
      });
  if (safe instanceof Element)
    for (const block of safe.querySelectorAll("*")) block.append("\n");
  const text = body.trim() || safe?.textContent?.trim() || "";
  const bytes = new TextEncoder().encode(text);
  return new TextDecoder().decode(bytes.subarray(0, 48_000), { stream: true });
}

type State =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "missing" }
  | { kind: "error"; message: string }
  | { kind: "open"; summary: MailSummary }
  | { kind: "collapsed"; summary: MailSummary };

export function useMailSummary(
  id: string,
  body: string,
  html: string,
  sent?: string,
  onAddWorkItem?: (item: WorkItem) => void,
) {
  const layer = useContext(SummaryLayer);
  const reference =
    sent && Number.isFinite(Date.parse(sent)) ? sent : undefined;
  const offset = reference
    ?.match(/(Z|[+-]\d{2}:?\d{2})(?:\s+\([^)]*\))?\s*$/i)?.[1]
    ?.replace(/^([+-]\d{2})(\d{2})$/, "$1:$2");
  const [state, setState] = useState<State>({ kind: "idle" });
  const request = useRef("");
  const triggerButton = useRef<HTMLButtonElement>(null);
  const overlayButton = useRef<HTMLButtonElement>(null);
  const [summaryViewport, setSummaryViewport] = useState<HTMLDivElement | null>(
    null,
  );
  const [moreContent, setMoreContent] = useState(false);
  const restoreFocus = useRef(false);
  const aiEnabled = useAiEnabled();
  const cancel = useCallback(() => {
    cancelMailAi(request.current);
    request.current = "";
  }, []);
  const reset = useCallback(() => {
    cancel();
    setState({ kind: "idle" });
  }, [cancel]);
  useEffect(() => {
    reset();
    const clear = () => {
      summaries.clear();
      reset();
    };
    window.addEventListener("anser-translation-config-changed", clear);
    return () => {
      window.removeEventListener("anser-translation-config-changed", clear);
      cancel();
    };
  }, [id, body, html, reference, reset, cancel]);
  useEffect(() => {
    if (!aiEnabled) reset();
  }, [aiEnabled, reset]);

  useEffect(() => {
    if (!restoreFocus.current) return;
    restoreFocus.current = false;
    (overlayButton.current ?? triggerButton.current)?.focus({
      preventScroll: true,
    });
  }, [state.kind]);
  useEffect(() => {
    if (!summaryViewport) return;
    const measure = () =>
      setMoreContent(
        summaryViewport.scrollHeight -
          summaryViewport.clientHeight -
          summaryViewport.scrollTop >
          1,
      );
    const observer = new ResizeObserver(measure);
    observer.observe(summaryViewport);
    if (summaryViewport.firstElementChild)
      observer.observe(summaryViewport.firstElementChild);
    summaryViewport.addEventListener("scroll", measure, { passive: true });
    measure();
    return () => {
      observer.disconnect();
      summaryViewport.removeEventListener("scroll", measure);
    };
  }, [summaryViewport]);

  function close() {
    restoreFocus.current = true;
    reset();
  }

  async function start() {
    if (!aiEnabled || request.current) return;
    layer?.claim(reset);
    if (state.kind === "collapsed") {
      setState({ ...state, kind: "open" });
      return;
    }
    const requestId = crypto.randomUUID();
    request.current = requestId;
    setState({ kind: "loading" });
    try {
      const config = await mailAiConfig();
      if (request.current !== requestId) return;
      if (!config) {
        setState({ kind: "missing" });
        return;
      }
      const text = summaryBody(body, html);
      if (!text) {
        setState({
          kind: "error",
          message: t("reader.summary.noTextSummarize"),
        });
        return;
      }
      const input = {
        kind: "summary",
        body: text,
        language: config.targetLanguage,
        reference: offset ? reference : undefined,
      };
      const key = JSON.stringify([
        "summary-v3",
        id,
        config.revision,
        input.language,
        input.reference,
        text,
      ]);
      const summary =
        summaries.get(key) ??
        (await call<MailSummary>("run_mail_ai", {
          requestId,
          revision: config.revision,
          input,
        }));
      if (request.current !== requestId) return;
      if (!summaries.has(key) && summaries.size >= 48) {
        const first = summaries.keys().next().value;
        if (first !== undefined) summaries.delete(first);
      }
      summaries.set(key, summary);
      setState({ kind: "open", summary });
    } catch (error) {
      if (request.current === requestId)
        setState({ kind: "error", message: mailAiError(error) });
    } finally {
      if (request.current === requestId) request.current = "";
    }
  }

  const expanded = ["open", "error", "missing"].includes(state.kind);
  const action =
    state.kind === "loading"
      ? t("reader.summary.cancelSummary")
      : expanded
        ? t("reader.summary.hideSummary")
        : state.kind === "collapsed"
          ? t("reader.summary.showSummary")
          : t("reader.summary.summarizeEmail");
  const trigger = (ready: boolean) => (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          ref={triggerButton}
          size="icon-sm"
          variant={
            expanded || state.kind === "collapsed" ? "secondary" : "ghost"
          }
          aria-label={action}
          aria-expanded={expanded}
          disabled={!ready}
          onClick={() => {
            if (expanded || state.kind === "loading") reset();
            else void start();
          }}
        >
          {state.kind === "loading" ? (
            <LoaderCircle className="animate-spin" />
          ) : (
            <Sparkles />
          )}
        </Button>
      </TooltipTrigger>
      <TooltipContent>{action}</TooltipContent>
    </Tooltip>
  );

  let overlay;
  if (state.kind === "loading" || state.kind === "collapsed") {
    overlay = (
      <Button
        ref={overlayButton}
        variant="outline"
        className="mail-status-pill"
        onClick={() => {
          if (state.kind === "loading") close();
          else {
            restoreFocus.current = true;
            void start();
          }
        }}
        aria-label={
          state.kind === "loading"
            ? t("reader.summary.cancelSummary")
            : t("reader.summary.showSummary")
        }
      >
        {state.kind === "loading" ? (
          <LoaderCircle className="animate-spin" />
        ) : (
          <Sparkles />
        )}
        {state.kind === "loading" ? (
          <>
            <span role="status">{t("reader.summary.summarizingEmail")}</span>
            <span className="mail-status-action">{t("common.cancel")}</span>
          </>
        ) : (
          t("reader.summary.emailSummary")
        )}
      </Button>
    );
  } else if (state.kind === "error" || state.kind === "missing") {
    overlay = (
      <Card
        className="mail-summary-result"
        aria-label={t("reader.summary.emailSummary")}
      >
        <CardHeader className="mail-summary-header">
          <Sparkles className="size-4" aria-hidden />
          <CardTitle className="flex-1 text-xs">
            {t("reader.summary.emailSummary")}
          </CardTitle>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t("common.close")}
            onClick={close}
          >
            <X />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 px-3.5 pb-3">
          <p role="alert" className="break-words">
            {state.kind === "missing"
              ? t("reader.summary.setModelMailAi")
              : state.message}
          </p>
          <div className="flex flex-wrap gap-2">
            {state.kind === "missing" ? (
              <Button
                size="sm"
                variant="outline"
                onClick={() =>
                  void openMailAiSettings().catch(() =>
                    toast.error(t("reader.summary.openAiSettingsFailed")),
                  )
                }
              >
                {t("reader.summary.openAiSettings")}
              </Button>
            ) : (
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  restoreFocus.current = true;
                  void start();
                }}
              >
                {t("common.retry")}
              </Button>
            )}
          </div>
        </CardContent>
      </Card>
    );
  } else if (state.kind === "open") {
    const { conclusion, points, reminders = [] } = state.summary;
    overlay = (
      <Card
        className="mail-summary-result"
        aria-label={t("reader.summary.emailSummary")}
      >
        <CardHeader className="mail-summary-header">
          <Sparkles className="size-4" aria-hidden />
          <CardTitle className="flex-1 text-xs">
            {t("reader.summary.emailSummary")}
          </CardTitle>
          <Button
            ref={overlayButton}
            size="icon-sm"
            variant="ghost"
            title={t("reader.summary.collapseSummary")}
            aria-label={t("reader.summary.collapseSummary")}
            onClick={() => {
              restoreFocus.current = true;
              setState({ ...state, kind: "collapsed" });
            }}
          >
            <Minus />
          </Button>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={t("common.close")}
            onClick={close}
          >
            <X />
          </Button>
        </CardHeader>
        <ScrollArea
          type="auto"
          fade="vertical"
          className="mail-summary-scroll"
          data-more-content={moreContent}
          viewportRef={setSummaryViewport}
          viewportProps={{
            tabIndex: 0,
            "aria-label": t("reader.summary.emailSummary"),
          }}
        >
          <CardContent className="flex flex-col gap-2.5 px-3 py-2.5 break-words select-text">
            <p className="leading-relaxed font-medium">{conclusion}</p>
            {!!points.length && (
              <ul className="flex list-disc flex-col gap-1 pl-4 leading-relaxed text-muted-foreground">
                {points.map((text, i) => (
                  <li key={i}>{text}</li>
                ))}
              </ul>
            )}
            {!!reminders.length && (
              <div className="mail-summary-dates pt-1">
                <p className="font-medium">
                  {t("reader.summary.emailReminders")}
                </p>
                <ul className="mt-1.5 flex flex-col gap-2 leading-relaxed">
                  {reminders.map((reminder, i) => {
                    const instant =
                      offset && reminder.time
                        ? new Date(
                            `${reminder.date}T${reminder.time}:00${offset}`,
                          )
                        : null;
                    const local =
                      instant && Number.isFinite(+instant) ? instant : null;
                    const date = local ? workDate(local) : reminder.date;
                    const time = local
                      ? [local.getHours(), local.getMinutes()]
                          .map((v) => String(v).padStart(2, "0"))
                          .join(":")
                      : reminder.time;
                    return (
                      <li
                        key={i}
                        className="flex items-start justify-between gap-1.5"
                      >
                        <div className="flex min-w-0 flex-1 flex-col gap-1">
                          <p className="font-medium text-foreground">
                            {reminder.title}
                          </p>
                          <p className="text-muted-foreground tabular-nums">
                            {date} {time}
                          </p>
                          {reminder.evidence && (
                            <p
                              className="mail-summary-citation inline-flex max-w-full items-start gap-1 rounded-md bg-secondary/75 px-2 py-1 text-[11px] text-muted-foreground"
                              title={reminder.evidence}
                            >
                              <Quote
                                className="mt-0.5 size-3 shrink-0 opacity-75"
                                aria-hidden
                              />
                              <span className="line-clamp-2 min-w-0">
                                {reminder.evidence}
                              </span>
                            </p>
                          )}
                        </div>
                        {onAddWorkItem && (
                          <Button
                            size="icon-sm"
                            variant="ghost"
                            className="shrink-0"
                            title={t("reader.summary.addCalendar")}
                            aria-label={t("reader.summary.addCalendar")}
                            onClick={() =>
                              onAddWorkItem({
                                ...newWorkItem(date),
                                title: reminder.title.slice(0, 200),
                                time,
                                mailId: id,
                                notes: reminder.evidence,
                              })
                            }
                          >
                            <CalendarPlus />
                          </Button>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}
          </CardContent>
        </ScrollArea>
        <CardFooter className="justify-end px-2 py-1">
          <Button
            className="h-7 text-[11px] [&_svg]:size-3"
            size="sm"
            variant="ghost"
            onClick={() =>
              void copyText(
                [
                  conclusion,
                  ...points,
                  ...reminders.map((reminder) => reminder.evidence),
                ].join("\n"),
              ).then((copied) => {
                if (copied) toast.success(t("reader.summary.copied"));
                else toast.error(t("reader.summary.copySummaryFailed"));
              })
            }
          >
            <Copy />
            {t("workbench.report.copySummary")}
          </Button>
        </CardFooter>
      </Card>
    );
  }
  return {
    trigger,
    overlay:
      overlay &&
      (layer ? layer.host && createPortal(overlay, layer.host) : overlay),
  };
}
