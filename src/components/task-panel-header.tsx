import { t } from "@/lib/i18n";
import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { ChevronDown, RefreshCw } from "lucide-react";
import { cn } from "@/lib/utils";
import { toast } from "sonner";
import { Button, ButtonLabel } from "./ui/button";
import { CardHeader } from "./ui/card";
import { Collapsible, CollapsibleTrigger } from "./ui/collapsible";

export const TaskPanelExpansionContext = createContext<Map<
  string,
  boolean
> | null>(null);

export function TaskPanelCollapsible({
  children,
  defaultOpen,
  remember,
}: {
  children: ReactNode;
  defaultOpen?: boolean;
  remember?: string;
}) {
  const expansion = useContext(TaskPanelExpansionContext);
  return (
    <Collapsible
      asChild
      defaultOpen={
        (remember ? expansion?.get(remember) : undefined) ?? defaultOpen
      }
      onOpenChange={
        remember && expansion
          ? (open) => expansion.set(remember, open)
          : undefined
      }
    >
      {children}
    </Collapsible>
  );
}

export function TaskPanelHeader({
  title,
  description,
  badge,
  onRefresh,
}: {
  title: string;
  description: ReactNode;
  badge?: ReactNode;
  onRefresh: () => Promise<void>;
}) {
  return (
    <CardHeader className="task-panel-header flex flex-row items-center gap-2 px-4">
      <CollapsibleTrigger asChild>
        <Button
          variant="ghost"
          aria-label={t("tasks.expandCollapse", { value0: title })}
          className="group h-auto min-w-0 flex-1 items-center justify-start gap-4 px-2 py-1 text-left whitespace-normal"
        >
          <span className="flex min-w-0 flex-1 flex-col gap-2">
            <span className="flex flex-wrap items-center gap-2">
              <span className="font-semibold">{title}</span>
              {badge}
            </span>
            <span className="text-sm leading-relaxed font-normal text-muted-foreground">
              {description}
            </span>
          </span>
          <ChevronDown className="shrink-0 transition-transform group-data-[state=open]:rotate-180 motion-reduce:transition-none" />
        </Button>
      </CollapsibleTrigger>
      <TaskRefreshButton
        label={t("tasks.refresh", { value0: title })}
        onRefresh={onRefresh}
      />
    </CardHeader>
  );
}

export function TaskRefreshButton({
  label,
  onRefresh,
  variant = "ghost",
  iconOnly = false,
}: {
  label: string;
  onRefresh: () => Promise<void>;
  variant?: "ghost" | "outline";
  iconOnly?: boolean;
}) {
  const [refreshing, setRefreshing] = useState(false);
  const pending = useRef(false);
  const live = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
      clearTimeout(timer.current);
    };
  }, []);

  async function refresh() {
    if (pending.current) return;
    pending.current = true;
    setRefreshing(true);
    const started = performance.now();
    try {
      await onRefresh();
    } catch (error) {
      if (live.current) toast.error(String(error));
    } finally {
      // Keep even a fast local read visible; never delay publishing fresh data.
      if (live.current) {
        timer.current = setTimeout(
          () => {
            pending.current = false;
            setRefreshing(false);
          },
          Math.max(0, 600 - (performance.now() - started)),
        );
      }
    }
  }

  return (
    <Button
      variant={variant}
      size={iconOnly ? "icon-sm" : "sm"}
      aria-label={label}
      title={iconOnly ? label : undefined}
      aria-busy={refreshing}
      disabled={refreshing}
      onClick={() => void refresh()}
    >
      <RefreshCw
        data-icon="inline-start"
        className={cn(refreshing && "animate-spin motion-reduce:animate-none")}
      />
      {!iconOnly && (
        <ButtonLabel
          aria-live="polite"
          reserve={[t("common.refresh"), t("tasks.refreshing")]}
        >
          {refreshing ? t("tasks.refreshing") : t("common.refresh")}
        </ButtonLabel>
      )}
    </Button>
  );
}
