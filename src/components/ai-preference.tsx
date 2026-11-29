import { t } from "@/lib/i18n";
import type { useAiPreference } from "@/hooks/use-ai-preference";
import { toast } from "sonner";
import {
  Card,
  CardAction,
  CardDescription,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Label } from "./ui/label";
import { Switch } from "./ui/switch";

export function AiPreference({
  preference,
}: {
  preference: ReturnType<typeof useAiPreference>;
}) {
  return (
    <Card className="workspace-settings-card">
      <CardHeader>
        <CardTitle>
          <Label htmlFor="ai-enabled">{t("ai.preference.aiFeatures")}</Label>
        </CardTitle>
        <CardDescription id="ai-enabled-description">
          {t("ai.preference.aiTranslationSummariesWriting")}
        </CardDescription>
        <CardAction className="self-center">
          <Switch
            id="ai-enabled"
            aria-describedby="ai-enabled-description"
            checked={preference.enabled}
            disabled={!preference.ready || preference.saving}
            onCheckedChange={(enabled) =>
              void preference
                .change(enabled)
                .catch(() =>
                  toast.error(t("ai.preference.saveAiPreferenceFailed")),
                )
            }
          />
        </CardAction>
      </CardHeader>
    </Card>
  );
}
