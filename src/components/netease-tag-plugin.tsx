import { useState } from "react";
import { toast } from "sonner";
import { call } from "@/lib/api";
import { t } from "@/lib/i18n";
import type { NeteaseTagPlugin } from "@/lib/types";
import { Badge } from "./ui/badge";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Switch } from "./ui/switch";

export function NeteaseTagPluginSettings({
  state,
  onChanged,
}: {
  state?: NeteaseTagPlugin;
  onChanged: () => void;
}) {
  const [busy, setBusy] = useState("");
  const enabled = state?.enabled ?? true;
  const localSync = state?.localSync ?? false;

  async function update(
    command: "set_netease_tag_plugin" | "set_netease_tag_local_sync",
    value: boolean,
  ) {
    if (busy) return;
    setBusy(command);
    try {
      await call<NeteaseTagPlugin>(command, { enabled: value });
      toast.success(
        command === "set_netease_tag_plugin"
          ? t(
              value
                ? "plugins.neteaseTags.enabledToast"
                : "plugins.neteaseTags.disabledToast",
            )
          : t(
              value
                ? "plugins.neteaseTags.localSyncEnabledToast"
                : "plugins.neteaseTags.localSyncDisabledToast",
            ),
      );
      onChanged();
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy("");
    }
  }

  return (
    <Card>
      <CardHeader>
        <div className="flex items-start justify-between gap-4">
          <div className="space-y-1">
            <CardTitle className="flex items-center gap-2 text-base">
              {t("plugins.neteaseTags.title")}
              <Badge variant={enabled ? "secondary" : "outline"}>
                {enabled
                  ? t("plugins.neteaseTags.enabled")
                  : t("plugins.neteaseTags.disabled")}
              </Badge>
            </CardTitle>
            <CardDescription>
              {t("plugins.neteaseTags.description")}
            </CardDescription>
          </div>
          <Switch
            aria-label={t("plugins.neteaseTags.toggle")}
            checked={enabled}
            disabled={!!busy}
            onCheckedChange={(value) =>
              void update("set_netease_tag_plugin", value)
            }
          />
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid grid-cols-2 gap-3 text-sm">
          <div>
            <div className="text-muted-foreground">
              {t("plugins.neteaseTags.connectedAccounts")}
            </div>
            <div className="tabular-nums">{state?.connectedAccounts ?? 0}</div>
          </div>
          <div>
            <div className="text-muted-foreground">
              {t("plugins.neteaseTags.importedTags")}
            </div>
            <div className="tabular-nums">{state?.importedTagCount ?? 0}</div>
          </div>
        </div>
        <div className="flex items-start justify-between gap-4 rounded-lg border p-3">
          <div className="space-y-1">
            <div className="text-sm font-medium">
              {t("plugins.neteaseTags.localSync")}
            </div>
            <p className="text-xs text-muted-foreground">
              {t("plugins.neteaseTags.localSyncDescription")}
            </p>
          </div>
          <Switch
            size="sm"
            aria-label={t("plugins.neteaseTags.localSync")}
            checked={localSync}
            disabled={!enabled || !!busy}
            onCheckedChange={(value) =>
              void update("set_netease_tag_local_sync", value)
            }
          />
        </div>
        <p className="text-xs text-muted-foreground">
          {t("plugins.neteaseTags.footnote")}
        </p>
      </CardContent>
    </Card>
  );
}
