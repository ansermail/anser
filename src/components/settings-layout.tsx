import { t } from "@/lib/i18n";
import { observeScrollFade } from "@/lib/scroll-fade";
import {
  createContext,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  Archive,
  History,
  Info,
  Mail,
  Puzzle,
  SlidersHorizontal,
  SquarePen,
} from "lucide-react";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "./ui/tabs";
import { Badge } from "./ui/badge";

const sections = [
  {
    value: "accounts",
    get label() {
      return t("account.emailAccounts");
    },
    icon: Mail,
  },
  {
    value: "archive",
    get label() {
      return t("archive.localArchive");
    },
    icon: Archive,
  },
  {
    value: "preferences",
    get label() {
      return t("app.preferences");
    },
    icon: SlidersHorizontal,
  },
  {
    value: "plugins",
    get label() {
      return t("app.plugins");
    },
    icon: Puzzle,
  },
  {
    value: "composing",
    get label() {
      return t("reader.readingComposing");
    },
    icon: SquarePen,
  },
  {
    value: "tasks",
    get label() {
      return t("app.backgroundTasks");
    },
    icon: History,
  },
  {
    value: "about",
    get label() {
      return t("app.aboutAnser");
    },
    icon: Info,
  },
] as const;

const SettingsTabActive = createContext(true);

export function useSettingsTabActive() {
  return useContext(SettingsTabActive);
}

type Section = (typeof sections)[number]["value"];

export function SettingsLayout({
  value,
  onValueChange,
  accountCount,
  ...panels
}: {
  value: string;
  onValueChange: (value: string) => void;
  accountCount: number;
} & Record<Section, ReactNode>) {
  const container = useRef<HTMLDivElement>(null);
  const navigation = useRef<HTMLDivElement>(null);
  const panelContainer = useRef<HTMLDivElement>(null);
  const scrollPositions = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    if (panelContainer.current)
      panelContainer.current.scrollTop =
        scrollPositions.current.get(value) ?? 0;
  }, [value]);
  useEffect(() => {
    if (panelContainer.current)
      return observeScrollFade(panelContainer.current, "vertical");
  }, []);
  const [compact, setCompact] = useState(false);
  useLayoutEffect(() => {
    const el = navigation.current;
    if (!compact || !el) return;
    const reveal = () => {
      const selected = el.querySelector<HTMLElement>('[aria-selected="true"]');
      if (!selected || el.scrollWidth <= el.clientWidth) return;
      const offset =
        selected.getBoundingClientRect().left - el.getBoundingClientRect().left;
      if (offset < 0 || offset + selected.offsetWidth > el.clientWidth)
        el.scrollLeft += offset - (el.clientWidth - selected.offsetWidth) / 2;
    };
    reveal();
    const observer = new ResizeObserver(reveal);
    observer.observe(el);
    return () => observer.disconnect();
  }, [compact, value]);
  useEffect(() => {
    if (compact && navigation.current)
      return observeScrollFade(navigation.current, "horizontal");
  }, [compact]);
  useEffect(() => {
    const element = container.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      setCompact(entry.contentRect.width < 900);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  return (
    <div ref={container} className="settings-layout-container">
      <Tabs
        value={value}
        onValueChange={onValueChange}
        orientation={compact ? "horizontal" : "vertical"}
        className="settings-layout"
      >
        <TabsList
          ref={navigation}
          aria-label={t("settings.categories")}
          className="settings-navigation"
        >
          {sections.map((section) => (
            <TabsTrigger key={section.value} value={section.value}>
              <section.icon />
              <span>{section.label}</span>
              {section.value === "accounts" && accountCount > 0 && (
                <Badge variant="secondary" className="ml-auto tabular-nums">
                  {accountCount}
                </Badge>
              )}
            </TabsTrigger>
          ))}
        </TabsList>
        <div
          ref={panelContainer}
          className="settings-panels"
          onScroll={(event) =>
            scrollPositions.current.set(value, event.currentTarget.scrollTop)
          }
        >
          {sections.map((section) => (
            <TabsContent
              key={section.value}
              value={section.value}
              forceMount
              hidden={value !== section.value}
              className="settings-section"
            >
              <SettingsTabActive.Provider value={value === section.value}>
                {panels[section.value]}
              </SettingsTabActive.Provider>
            </TabsContent>
          ))}
        </div>
      </Tabs>
    </div>
  );
}
