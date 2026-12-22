import { useSidebar } from "./ui/sidebar";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "./ui/sheet";
import { Button } from "./ui/button";
import { ArrowLeft } from "lucide-react";
import { t } from "@/lib/i18n";
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  usePanelRef,
  type Layout,
  type LayoutChangedMeta,
} from "react-resizable-panels";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "./ui/resizable";

// Two panes need a 280px list, a 400px reading area and the shell insets.
export const twoPaneWidth = 280 + 400 + 28;
export const threePaneWidth = twoPaneWidth + 288;

function readLayout(
  key: string,
  ids: string[],
  legacyKey?: string,
): Layout | undefined {
  for (const candidate of [key, legacyKey].filter(Boolean) as string[]) {
    try {
      const value = JSON.parse(localStorage.getItem(candidate) || "null");
      if (
        value &&
        ids.every(
          (id) =>
            Number.isFinite(value[id]) && value[id] > 0 && value[id] < 100,
        ) &&
        Math.abs(ids.reduce((sum, id) => sum + value[id], 0) - 100) < 0.1
      )
        return value;
    } catch {
      /* Discard an invalid saved layout. */
    }
  }
}
function remember(key: string, layout: Layout) {
  try {
    localStorage.setItem(key, JSON.stringify(layout));
  } catch {
    /* Resizing works even when storage is unavailable. */
  }
}

// A temporary constraint (drawer, single pane or expanded reader) is not a
// resize gesture. Restore the last user width when the pane becomes visible.
function usePreferredPanel(
  key: string,
  first: string,
  second: string,
  initial: number,
  hidden: boolean,
  reserve = 0,
) {
  const panel = usePanelRef();
  const group = useRef<HTMLDivElement>(null);
  const [layout] = useState(() =>
    readLayout(key, [first, second], key.replace("anser-", "yanxin-")),
  );
  const preferred = useRef<number | string | undefined>(
    layout ? `${layout[first]}%` : undefined,
  );
  useEffect(() => {
    const el = group.current;
    if (hidden || !el) return;
    let frame: number;
    const restore = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        if (!el.clientWidth) return;
        const size =
          preferred.current ??
          Math.max(0, Math.min(initial, el.clientWidth - reserve));
        panel.current?.resize(size);
      });
    };
    restore();
    const observer = new ResizeObserver(restore);
    observer.observe(el);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [hidden, initial, panel, reserve]);
  function onLayoutChanged(next: Layout, meta: LayoutChangedMeta) {
    if (hidden || !meta.isUserInteraction || next[first] <= 0) return;
    preferred.current = panel.current?.getSize().inPixels ?? `${next[first]}%`;
    remember(key, meta.requestedLayout ?? next);
  }
  return { panel, group, layout, onLayoutChanged };
}

export function NavigationLayout({
  sidebar,
  children,
  open,
  expanded,
}: {
  sidebar: ReactNode;
  children: ReactNode;
  open: boolean;
  expanded: boolean;
}) {
  const { isMobile, openMobile, setOpenMobile } = useSidebar();
  const hidden = isMobile || !open || expanded;
  useEffect(() => {
    if (!isMobile) setOpenMobile(false);
  }, [isMobile, setOpenMobile]);
  const { panel, group, layout, onLayoutChanged } = usePreferredPanel(
    "anser-navigation-layout",
    "navigation",
    "workspace",
    288,
    hidden,
  );
  return (
    <>
      {isMobile && (
        <Sheet open={openMobile} onOpenChange={setOpenMobile}>
          <SheetContent
            side="left"
            className="navigation-drawer"
            aria-describedby={undefined}
            onOpenAutoFocus={(event) => {
              const drawer = event.currentTarget as HTMLElement;
              const target =
                drawer.querySelector<HTMLElement>(".nav-item.active") ??
                drawer.querySelector<HTMLElement>(".compose-button");
              if (target) {
                event.preventDefault();
                target.focus({ preventScroll: true });
              }
            }}
            onClick={(event) => {
              if (
                event.target instanceof Element &&
                event.target.closest(".nav-item, .compose-button")
              )
                setOpenMobile(false);
            }}
            onCloseAutoFocus={(event) => {
              const trigger = group.current?.querySelector<HTMLElement>(
                "[data-slot=sidebar-trigger]",
              );
              if (trigger && !document.querySelector(".compose-workspace")) {
                event.preventDefault();
                trigger.focus({ preventScroll: true });
              }
            }}
          >
            <SheetHeader className="sr-only">
              <SheetTitle>{t("app.navigation")}</SheetTitle>
            </SheetHeader>
            {sidebar}
          </SheetContent>
        </Sheet>
      )}
      <ResizablePanelGroup
        className="navigation-layout"
        data-drawer={isMobile || undefined}
        orientation="horizontal"
        resizeTargetMinimumSize={{ fine: 16, coarse: 24 }}
        defaultLayout={layout}
        elementRef={group}
        onLayoutChanged={onLayoutChanged}
      >
        <ResizablePanel
          id="navigation"
          inert={hidden}
          aria-hidden={hidden}
          panelRef={panel}
          defaultSize={288}
          minSize={hidden ? 0 : 220}
          maxSize={hidden ? 0 : 380}
          groupResizeBehavior="preserve-pixel-size"
          className="navigation-panel"
        >
          {!isMobile && sidebar}
        </ResizablePanel>
        <ResizableHandle
          withHandle
          aria-label={t("window.layout.resizeNavigationPane")}
          className={`navigation-handle ${hidden ? "handle-hidden" : ""}`}
          disabled={hidden}
        />
        <ResizablePanel
          id="workspace"
          minSize={isMobile ? 0 : 620}
          className="workspace-resizable-panel"
        >
          {children}
        </ResizablePanel>
      </ResizablePanelGroup>
    </>
  );
}

export function MailLayout({
  single,
  onBack,
  list,
  children,
  expanded,
}: {
  single?: "list" | "reader";
  onBack: () => void;
  list: ReactNode;
  children: ReactNode;
  expanded: boolean;
}) {
  const { isMobile } = useSidebar();
  const { panel, group, layout, onLayoutChanged } = usePreferredPanel(
    "anser-mail-layout",
    "mail-list",
    "mail-reader",
    340,
    expanded || !!single,
    400 + 1, // Reserve the reader and the separator until the user chooses a width.
  );
  const back = useRef<HTMLButtonElement>(null);
  const returnFocus = useRef(false);
  useEffect(() => {
    if (single === "reader") {
      if (!document.querySelector('[role="dialog"]'))
        back.current?.focus({ preventScroll: true });
    } else if (returnFocus.current) {
      returnFocus.current = false;
      const target =
        group.current?.querySelector<HTMLElement>(
          ".mail-row.selected .mail-row-main",
        ) ??
        group.current?.querySelector<HTMLElement>(
          ".message-list [data-slot=sidebar-trigger]",
        );
      target?.focus({ preventScroll: true });
    }
  }, [single, group]);
  return (
    <ResizablePanelGroup
      className="mail-workspace"
      data-single={single}
      orientation="horizontal"
      resizeTargetMinimumSize={{ fine: 16, coarse: 24 }}
      defaultLayout={layout}
      elementRef={group}
      onLayoutChanged={onLayoutChanged}
    >
      <ResizablePanel
        id="mail-list"
        inert={expanded || single === "reader"}
        aria-hidden={expanded || single === "reader"}
        panelRef={panel}
        defaultSize={340}
        minSize={expanded || single ? 0 : 280}
        maxSize={expanded ? 0 : 560}
        className="mail-list-panel"
      >
        {list}
      </ResizablePanel>
      <ResizableHandle
        withHandle
        aria-label={t("window.layout.resizeMessageListReading")}
        className={`mail-pane-handle ${expanded ? "handle-hidden" : ""}`}
        disabled={expanded || !!single}
      />
      <ResizablePanel
        id="mail-reader"
        // The list's minimum width also bounds the reader's maximum width.
        minSize={single ? 0 : isMobile ? 400 : 320}
        inert={single === "list"}
        aria-hidden={single === "list"}
        className="mail-reader-panel"
      >
        {single === "reader" && (
          <Button
            ref={back}
            variant="ghost"
            size="sm"
            className="reader-back"
            onClick={() => {
              returnFocus.current = true;
              onBack();
            }}
          >
            <ArrowLeft data-icon="inline-start" />
            {t("reader.backToList")}
          </Button>
        )}
        {children}
      </ResizablePanel>
    </ResizablePanelGroup>
  );
}
