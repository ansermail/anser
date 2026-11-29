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

export function ComposeQuoteSettings({
  englishQuoteHeader,
  ready,
  saving,
  onChange,
}: {
  englishQuoteHeader: boolean;
  ready: boolean;
  saving: boolean;
  onChange: (enabled: boolean) => void;
}) {
  return (
    <Card className="compose-quote-settings-card">
      <CardHeader>
        <CardTitle>
          <Label htmlFor="english-quote-header">
            {t("compose.quote.englishReplyForwardHeaders")}
          </Label>
        </CardTitle>
        <CardDescription id="english-quote-header-description">
          {t("compose.quote.standardEnglishRfcHeaders")}
        </CardDescription>
        <CardAction className="self-center">
          <Switch
            id="english-quote-header"
            aria-label={t("compose.quote.englishHeadersRepliesForwards")}
            aria-describedby="english-quote-header-description"
            checked={englishQuoteHeader}
            disabled={!ready || saving}
            onCheckedChange={onChange}
          />
        </CardAction>
      </CardHeader>
    </Card>
  );
}
