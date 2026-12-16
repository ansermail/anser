import { t } from "@/lib/i18n";
import {
  Card,
  CardAction,
  CardDescription,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Label } from "./ui/label";
import { Switch } from "./ui/switch";

export function MailTabSettings({
  enabled,
  disabled,
  onChange,
}: {
  enabled: boolean;
  disabled: boolean;
  onChange: (enabled: boolean) => void;
}) {
  return (
    <Card className="workspace-settings-card">
      <CardHeader>
        <CardTitle>
          <Label htmlFor="mail-tabs-enabled">{t("reader.tabs.label")}</Label>
        </CardTitle>
        <CardDescription id="mail-tabs-description">
          {t("reader.tabs.settingDescription")}
        </CardDescription>
        <CardAction className="self-center">
          <Switch
            id="mail-tabs-enabled"
            aria-describedby="mail-tabs-description"
            checked={enabled}
            disabled={disabled}
            onCheckedChange={onChange}
          />
        </CardAction>
      </CardHeader>
    </Card>
  );
}
