import { useEffect, useState } from "react";
import { LoaderCircle, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { call } from "@/lib/api";
import { t } from "@/lib/i18n";
import { formatSize } from "@/lib/providers";
import type { Preferences, ReadingCacheStatus } from "@/lib/types";
import { useConfirmation } from "@/hooks/use-confirmation";
import { Button, ButtonLabel } from "./ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Label } from "./ui/label";
import { SelectField, SelectOption } from "./ui/select-field";
import { Separator } from "./ui/separator";
import { Skeleton } from "./ui/skeleton";

const retentionOptions = [0, 7, 30, 90, 365];
const limitOptions = [
  { value: 256, label: "256 MB" },
  { value: 512, label: "512 MB" },
  { value: 1024, label: "1 GB" },
  { value: 2048, label: "2 GB" },
  { value: 4096, label: "4 GB" },
];

function cacheSize(bytes: number) {
  const gigabyte = 1024 * 1024 * 1024;
  if (bytes < gigabyte) return formatSize(bytes);
  const value = bytes / gigabyte;
  return `${Number.isInteger(value) ? value : value.toFixed(1)} GB`;
}

export function ReadingCacheSettings() {
  const [preferences, setPreferences] = useState<Preferences | null>(null);
  const [status, setStatus] = useState<ReadingCacheStatus | null>(null);
  const [days, setDays] = useState(30);
  const [limitMb, setLimitMb] = useState(1024);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [clearing, setClearing] = useState(false);
  const { askConfirmation, confirmationDialog } = useConfirmation();

  useEffect(() => {
    let live = true;
    Promise.all([
      call<Preferences>("get_preferences"),
      call<ReadingCacheStatus>("reading_cache_status"),
    ])
      .then(([preferences, status]) => {
        if (!live) return;
        setPreferences(preferences);
        setStatus(status);
        setDays(preferences.readingCacheDays ?? 30);
        setLimitMb(preferences.readingCacheLimitMb ?? 1024);
      })
      .catch((error) => {
        if (live) toast.error(String(error));
      })
      .finally(() => {
        if (live) setLoading(false);
      });
    return () => {
      live = false;
    };
  }, []);

  const changed =
    !!preferences &&
    (days !== (preferences.readingCacheDays ?? 30) ||
      limitMb !== (preferences.readingCacheLimitMb ?? 1024));

  async function save() {
    if (!preferences) return;
    setSaving(true);
    try {
      const current = await call<Preferences>("get_preferences");
      const next = {
        ...current,
        readingCacheDays: days,
        readingCacheLimitMb: limitMb,
      };
      await call("save_preferences", { preferences: next });
      setPreferences(next);
      const nextStatus = await call<ReadingCacheStatus>("reading_cache_status");
      setStatus(nextStatus);
      toast.success(t("reader.cache.readingCacheSettingsSaved"));
    } catch (error) {
      toast.error(String(error));
    } finally {
      setSaving(false);
    }
  }

  async function clear() {
    if (
      !(await askConfirmation({
        title: t("reader.cache.clearReadingCache"),
        description: t("reader.cache.cachedBodiesAttachmentsRemoved"),
        action: t("reader.cache.clearCache"),
        destructive: true,
      }))
    )
      return;
    setClearing(true);
    try {
      setStatus(await call<ReadingCacheStatus>("clear_reading_cache"));
      toast.success(t("reader.cache.readingCacheCleared"));
    } catch (error) {
      toast.error(String(error));
    } finally {
      setClearing(false);
    }
  }

  return (
    <Card className="reading-cache-card">
      <CardHeader>
        <CardTitle>{t("reader.cache.readingCache")}</CardTitle>
        <CardDescription>
          {t("reader.cache.temporaryLocalCopiesOnline")}
        </CardDescription>
        <CardAction className="self-center">
          <div className="settings-form-actions">
            <span className="text-xs text-muted-foreground" aria-live="polite">
              {changed ? t("common.unsaved") : ""}
            </span>
            <Button
              size="sm"
              variant={changed ? "default" : "outline"}
              aria-busy={saving}
              disabled={loading || saving || !changed}
              onClick={() => void save()}
            >
              <ButtonLabel
                reserve={[t("common.action.save"), t("common.saving")]}
                reserveIcon
                icon={
                  saving && (
                    <LoaderCircle
                      data-icon="inline-start"
                      className="animate-spin"
                    />
                  )
                }
              >
                {saving ? t("common.saving") : t("common.action.save")}
              </ButtonLabel>
            </Button>
          </div>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <div className="settings-cache-rows">
          <div className="settings-tool-row">
            <Label htmlFor="reading-cache-days">{t("reader.cache.keep")}</Label>
            <SelectField
              id="reading-cache-days"
              className="settings-choice"
              aria-label={t("reader.cache.readingCacheRetention")}
              value={days}
              disabled={loading || saving}
              onValueChange={(value) => setDays(Number(value))}
            >
              {retentionOptions.map((value) => (
                <SelectOption key={value} value={value}>
                  {value === 0
                    ? t("reader.cache.off")
                    : t("reader.cache.days", { value0: value })}
                </SelectOption>
              ))}
            </SelectField>
          </div>
          <div className="settings-tool-row">
            <Label htmlFor="reading-cache-limit">
              {t("reader.cache.sizeLimit")}
            </Label>
            <SelectField
              id="reading-cache-limit"
              className="settings-choice"
              aria-label={t("reader.cache.readingCacheSizeLimit")}
              value={limitMb}
              disabled={loading || saving}
              onValueChange={(value) => setLimitMb(Number(value))}
            >
              {limitOptions.map((option) => (
                <SelectOption key={option.value} value={option.value}>
                  {option.label}
                </SelectOption>
              ))}
            </SelectField>
          </div>
        </div>
        <Separator />
        <div className="settings-tool-row flex-wrap items-center justify-between gap-4">
          <div className="flex flex-col gap-1">
            <span className="text-xs text-muted-foreground">
              {t("reader.cache.usage")}
            </span>
            {loading ? (
              <Skeleton aria-label={t("common.loading")} className="h-4 w-24" />
            ) : (
              <p className="text-sm font-medium tabular-nums">
                {status
                  ? t("reader.cache.messages", {
                      value0: status.entries,
                      value1: cacheSize(status.bytes),
                    })
                  : t("reader.cache.readingCacheUnavailable")}
              </p>
            )}
          </div>
          <Button
            variant="outline"
            className="text-destructive hover:text-destructive"
            size="sm"
            aria-busy={clearing}
            disabled={loading || clearing || !status?.entries}
            onClick={() => void clear()}
          >
            {clearing ? (
              <LoaderCircle data-icon="inline-start" className="animate-spin" />
            ) : (
              <Trash2 data-icon="inline-start" />
            )}
            <ButtonLabel
              reserve={[t("reader.cache.clearCache"), t("common.clearing")]}
            >
              {clearing ? t("common.clearing") : t("reader.cache.clearCache")}
            </ButtonLabel>
          </Button>
        </div>
      </CardContent>
      {confirmationDialog}
    </Card>
  );
}
