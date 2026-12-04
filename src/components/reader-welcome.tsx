import { useEffect, useState, type PointerEvent, type Ref } from "react";
import {
  ArrowRight,
  Inbox,
  Plus,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { t } from "@/lib/i18n";

export function ReaderWelcome({
  hasAccounts,
  unread,
  syncing,
  syncEmail,
  showBrowserNote,
  onOpenActivity,
  logoRef,
  onAddAccount,
  onOpenDemo,
}: {
  hasAccounts: boolean;
  unread: number;
  syncing: boolean;
  syncEmail: string;
  showBrowserNote: boolean;
  onOpenActivity?: () => void;
  logoRef: Ref<HTMLButtonElement>;
  onAddAccount: () => void;
  onOpenDemo: () => void;
}) {
  const [welcomeHour, setWelcomeHour] = useState(() => new Date().getHours());
  const [welcomeRipple, setWelcomeRipple] = useState(0);
  useEffect(() => {
    const updateHour = () => {
      const next = new Date().getHours();
      setWelcomeHour((current) => (current === next ? current : next));
    };
    const timer = window.setInterval(updateHour, 60_000);
    const onVisibility = () => {
      if (document.visibilityState === "visible") updateHour();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);
  function welcomeGreeting(hour: number) {
    if (hour >= 5 && hour < 11) return t("app.goodMorning");
    if (hour >= 11 && hour < 14) return t("app.goodMidday");
    if (hour >= 14 && hour < 18) return t("app.goodAfternoon");
    if (hour >= 18 && hour < 23) return t("app.goodEvening");
    return t("app.quietNight");
  }
  function handleWelcomePointerMove(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType === "touch") return;
    const rect = event.currentTarget.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const nx = Math.max(
      -1,
      Math.min(1, ((event.clientX - rect.left) / rect.width - 0.5) * 2),
    );
    const ny = Math.max(
      -1,
      Math.min(1, ((event.clientY - rect.top) / rect.height - 0.5) * 2),
    );
    event.currentTarget.style.setProperty("--wx", nx.toFixed(3));
    event.currentTarget.style.setProperty("--wy", ny.toFixed(3));
  }
  function resetWelcomePointer(event: PointerEvent<HTMLDivElement>) {
    event.currentTarget.style.setProperty("--wx", "0");
    event.currentTarget.style.setProperty("--wy", "0");
  }
  return (
    <div
      className="reader-welcome"
      onPointerMove={handleWelcomePointerMove}
      onPointerLeave={resetWelcomePointer}
    >
      <div
        className="welcome-art"
        data-syncing={syncing || syncEmail ? "true" : undefined}
      >
        <span className="welcome-aura" aria-hidden="true" />
        {welcomeRipple > 0 && (
          <span
            key={welcomeRipple}
            className="welcome-ripples"
            aria-hidden="true"
          >
            <span className="welcome-ripple one" />
            <span className="welcome-ripple two" />
          </span>
        )}
        <span className="welcome-parallax-core">
          <span className="welcome-logo-float">
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  className="welcome-logo-trigger"
                  ref={logoRef}
                  aria-label={
                    onOpenActivity ? t("mail.activity.open") : t("app.name")
                  }
                  onClick={
                    onOpenActivity ??
                    (() => setWelcomeRipple((count) => count + 1))
                  }
                >
                  <img
                    src={`${import.meta.env.BASE_URL}app-icon.png`}
                    alt=""
                    draggable={false}
                  />
                </Button>
              </TooltipTrigger>
              <TooltipContent side="bottom" sideOffset={8}>
                {onOpenActivity ? t("mail.activity.open") : t("app.name")}
              </TooltipContent>
            </Tooltip>
          </span>
        </span>
        <span className="welcome-parallax-inner" aria-hidden="true">
          <span className="orbit-wrap one">
            <span className="orbit one">
              <span className="art-dot dot-one" />
            </span>
          </span>
        </span>
        <span className="welcome-parallax-outer" aria-hidden="true">
          <span className="orbit-wrap two">
            <span className="orbit two">
              <span className="art-dot dot-two" />
            </span>
          </span>
        </span>
      </div>
      {syncing || syncEmail ? (
        <span className="eyebrow eyebrow-syncing">
          <span className="welcome-sync-dot" aria-hidden="true" />
          {syncEmail
            ? t("mail.sync.checkingAccount", {
                value0: syncEmail,
              })
            : t("mail.sync.checkingMail")}
        </span>
      ) : (
        <span className="eyebrow">{t("mail.activity.welcomeTagline")}</span>
      )}
      <h1>
        {hasAccounts
          ? welcomeGreeting(welcomeHour)
          : t("reader.mailThoughtfullyOrganized")}
      </h1>
      <p className="tabular-nums">
        {hasAccounts
          ? syncing || syncEmail
            ? t("mail.folder.checkingMailboxesNewMessages")
            : unread === 1
              ? t("mail.list.unreadMessageWaitingSelect")
              : unread > 1
                ? t("mail.list.unreadMessagesWaitingSelect", {
                    value0: unread,
                  })
                : t("reader.caughtMakeRoomWhat")
          : t("mail.folder.bringMailboxesTogetherGive")}
      </p>
      {!hasAccounts && (
        <div className="welcome-actions">
          <Button onClick={onAddAccount}>
            <Plus size={16} />
            {t("mail.folder.connectMyMailbox")}
          </Button>
          <Button variant="ghost" onClick={onOpenDemo}>
            {t("reader.first")}
            <ArrowRight size={15} />
          </Button>
        </div>
      )}
      <div className="welcome-features">
        <span>
          <Inbox size={17} />
          {t("reader.multipleAccounts")}
        </span>
        <span>
          <SlidersHorizontal size={17} />
          {t("reader.automaticFiling")}
        </span>
        <span>
          <ShieldCheck size={17} />
          {t("app.saveLocally")}
        </span>
      </div>
      {showBrowserNote && (
        <small className="browser-note">
          {t("reader.browserPreviewDesktopApp")}
        </small>
      )}
    </div>
  );
}
