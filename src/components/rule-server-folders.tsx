import { t } from "@/lib/i18n";
import { useEffect, useId, useState } from "react";
import { ArrowRight, CircleAlert, Info } from "lucide-react";
import { call } from "@/lib/api";
import type { Account, FolderSettings, Rule } from "@/lib/types";
import { SelectGroup } from "./ui/select";
import { SelectField, SelectOption } from "./ui/select-field";

export function RuleServerFolders({
  rule,
  account,
  onChange,
}: {
  rule: Rule;
  account?: Account;
  onChange: (rule: Rule) => void;
}) {
  const id = useId();
  const [settings, setSettings] = useState<FolderSettings | null>(null);
  const [error, setError] = useState("");
  const supported =
    !!account?.enabled &&
    account.protocol === "imap" &&
    account.provider !== "gmail";
  useEffect(() => {
    let live = true;
    setSettings(null);
    setError("");
    if (supported)
      void call<FolderSettings>("folder_settings", { id: account!.id })
        .then((s) => {
          if (live) setSettings(s);
        })
        .catch((e) => {
          if (live) setError(String(e));
        });
    return () => {
      live = false;
    };
  }, [account?.id, supported]);
  const folders =
    settings?.folders.filter((f) => f.selectable && !f.syncError) || [];
  return (
    <div className="grid gap-2">
      {!supported && (
        <p
          role="status"
          className="flex items-start gap-2 text-xs leading-5 text-muted-foreground"
        >
          <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          <span>{t("rules.folder.chooseEnabledImapAccount")}</span>
        </p>
      )}
      {error && (
        <p
          role="alert"
          className="flex items-start gap-2 text-xs leading-5 text-destructive"
        >
          <CircleAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          <span>
            {t("rules.folder.loadServerFoldersFailed")}
            {error}
          </span>
        </p>
      )}
      {supported && settings && !folders.length && (
        <p
          role="status"
          className="flex items-start gap-2 text-xs leading-5 text-muted-foreground"
        >
          <Info className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
          <span>{t("rules.folder.noAvailableFoldersExpand")}</span>
        </p>
      )}
      <>
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] sm:items-center">
          <SelectField
            id={`${id}-source`}
            className="w-full min-w-0"
            aria-label={t("rules.folder.ruleSourceFolder")}
            value={rule.sourceFolder || ""}
            disabled={!supported || !settings}
            onValueChange={(sourceFolder) =>
              onChange({
                ...rule,
                sourceFolder,
                destination:
                  rule.destination === sourceFolder ? "" : rule.destination,
              })
            }
          >
            <SelectGroup>
              <SelectOption value="">
                {t("rules.folder.selectSourceFolder")}
              </SelectOption>
              {folders.map((f) => (
                <SelectOption key={f.name} value={f.name}>
                  {f.displayName}
                </SelectOption>
              ))}
            </SelectGroup>
          </SelectField>
          <ArrowRight
            className="mx-auto size-4 rotate-90 text-muted-foreground sm:rotate-0"
            aria-hidden="true"
          />
          <SelectField
            id={`${id}-target`}
            className="w-full min-w-0"
            aria-label={t("rules.folder.ruleDestinationFolder")}
            value={rule.destination}
            disabled={!supported || !settings}
            onValueChange={(destination) => onChange({ ...rule, destination })}
          >
            <SelectGroup>
              <SelectOption value="">
                {t("rules.folder.selectDestinationFolder")}
              </SelectOption>
              {folders
                .filter((f) => f.name !== rule.sourceFolder)
                .map((f) => (
                  <SelectOption key={f.name} value={f.name}>
                    {f.displayName}
                  </SelectOption>
                ))}
            </SelectGroup>
          </SelectField>
        </div>
        {supported && settings && !!folders.length && (
          <p className="text-xs leading-5 text-muted-foreground">
            {rule.action === "serverMove"
              ? t("rules.folder.remoteMoveSummary")
              : t("rules.folder.remoteCopySummary")}
          </p>
        )}
      </>
    </div>
  );
}
