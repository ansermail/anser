import { Cloud, ShieldCheck } from "lucide-react";
import { t } from "@/lib/i18n";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
  TooltipProvider,
} from "./ui/tooltip";

/** Describes complete originals, independently of temporary reading caches. */
export function MailStorageStatus({
  savedLocally,
  demo = false,
}: {
  savedLocally?: boolean;
  demo?: boolean;
}) {
  const online = savedLocally === false;
  const Icon = online ? Cloud : ShieldCheck;
  return (
    <TooltipProvider>
      <Tooltip>
        <TooltipTrigger asChild>
          <span className="saved-chip" tabIndex={0}>
            <Icon size={13} aria-hidden="true" />
            {demo
              ? t("reader.storage.demoArchive")
              : online
                ? t("reader.storage.onlineNotFullySaved")
                : t("reader.storage.completeOriginalSaved")}
          </span>
        </TooltipTrigger>
        <TooltipContent className="max-w-72">
          {demo
            ? t("demo.mailbox.disclaimer")
            : online
              ? t("reader.storage.completeOriginalServerReading")
              : t("reader.storage.completeOriginalLocalArchive")}
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  );
}
