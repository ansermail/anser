import { useCallback, useLayoutEffect, useRef, type ReactNode } from "react";
import { ChevronDown, Mail, X } from "lucide-react";
import { t } from "@/lib/i18n";
import { useScrollFade } from "@/lib/scroll-fade";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "./ui/context-menu";
import { Button } from "./ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "./ui/tabs";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";

export type MailReaderTab = {
  id: string;
  subject: string;
  conversationId?: string;
};

type TabBarProps = {
  tabs: MailReaderTab[];
  value: string;
  onSelect: (value: string) => void;
  onClose: (remaining: MailReaderTab[], fallbackId: string) => void;
};

export function MailReaderTabs({
  children,
  ...bar
}: TabBarProps & { children: ReactNode }) {
  if (!bar.tabs.length) return <section className="reader">{children}</section>;

  return (
    <Tabs
      asChild
      className="gap-0"
      value={bar.value}
      onValueChange={bar.onSelect}
      activationMode="manual"
    >
      <section className="reader">
        <MailReaderTabBar {...bar} />
        <TabsContent
          key={bar.value}
          value={bar.value}
          className="mail-tab-content"
        >
          {children}
        </TabsContent>
      </section>
    </Tabs>
  );
}

function MailReaderTabBar({ tabs, value, onSelect, onClose }: TabBarProps) {
  const list = useRef<HTMLDivElement>(null);
  const observeScroll = useScrollFade("horizontal");
  const setList = useCallback(
    (node: HTMLDivElement | null) => {
      list.current = node;
      return observeScroll(node);
    },
    [observeScroll],
  );
  const focusAfterClose = useRef(false);
  useLayoutEffect(() => {
    const active = list.current?.querySelector<HTMLButtonElement>(
      '[role="tab"][aria-selected="true"]',
    );
    if (focusAfterClose.current) {
      focusAfterClose.current = false;
      active?.focus({ preventScroll: true });
    }
    active?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [tabs, value]);

  function close(remaining: MailReaderTab[], fallbackId = "") {
    focusAfterClose.current = true;
    onClose(remaining, fallbackId);
  }

  return (
    <div className="mail-reader-tab-bar">
      <TabsList
        ref={setList}
        variant="line"
        className="mail-reader-tab-list"
        aria-label={t("reader.tabs.label")}
      >
        {tabs.map((tab, index) => {
          const subject = tab.subject || t("outbox.noSubject");
          const closeLabel = t("reader.tabs.close", { value0: subject });
          function closeTab() {
            close(
              tabs.filter((item) => item.id !== tab.id),
              (tabs[index + 1] ?? tabs[index - 1])?.id,
            );
          }
          return (
            <ContextMenu key={tab.id}>
              <ContextMenuTrigger asChild>
                <div
                  className="mail-reader-tab"
                  data-active={value === tab.id || undefined}
                >
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <TabsTrigger
                        value={tab.id}
                        className="mail-reader-tab-title"
                        onKeyDown={(event) => {
                          if (event.key === "Delete") {
                            event.preventDefault();
                            closeTab();
                          }
                        }}
                        onAuxClick={(event) => {
                          if (event.button === 1) closeTab();
                        }}
                      >
                        <Mail />
                        <span>{subject}</span>
                      </TabsTrigger>
                    </TooltipTrigger>
                    <TooltipContent className="max-w-xs wrap-anywhere">
                      {subject}
                    </TooltipContent>
                  </Tooltip>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="mail-reader-tab-close"
                    tabIndex={-1}
                    aria-label={closeLabel}
                    title={closeLabel}
                    onClick={closeTab}
                  >
                    <X />
                  </Button>
                </div>
              </ContextMenuTrigger>
              <ContextMenuContent>
                <ContextMenuItem onSelect={closeTab}>
                  {t("reader.tabs.closeTab")}
                </ContextMenuItem>
                <ContextMenuItem
                  disabled={tabs.length === 1}
                  onSelect={() => close([tab], tab.id)}
                >
                  {t("reader.tabs.closeOthers")}
                </ContextMenuItem>
                <ContextMenuItem
                  disabled={index === 0}
                  onSelect={() => close(tabs.slice(index), tab.id)}
                >
                  {t("reader.tabs.closeLeft")}
                </ContextMenuItem>
                <ContextMenuItem
                  disabled={index === tabs.length - 1}
                  onSelect={() => close(tabs.slice(0, index + 1), tab.id)}
                >
                  {t("reader.tabs.closeRight")}
                </ContextMenuItem>
                <ContextMenuSeparator />
                <ContextMenuItem onSelect={() => close([])}>
                  {t("reader.tabs.closeAll")}
                </ContextMenuItem>
              </ContextMenuContent>
            </ContextMenu>
          );
        })}
      </TabsList>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            className="mail-reader-tab-picker"
            variant="ghost"
            size="icon-sm"
            aria-label={t("reader.tabs.showAll")}
            title={t("reader.tabs.showAll")}
          >
            <ChevronDown />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="mail-reader-tab-menu">
          <DropdownMenuRadioGroup value={value} onValueChange={onSelect}>
            {tabs.map((tab) => {
              const subject = tab.subject || t("outbox.noSubject");
              return (
                <DropdownMenuRadioItem key={tab.id} value={tab.id}>
                  <span className="truncate" title={subject}>
                    {subject}
                  </span>
                </DropdownMenuRadioItem>
              );
            })}
          </DropdownMenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
