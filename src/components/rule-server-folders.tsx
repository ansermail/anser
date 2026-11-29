import { t } from "@/lib/i18n";
import { useEffect, useId, useState } from "react";
import { call } from "@/lib/api";
import type { Account, FolderSettings, Rule } from "@/lib/types";
import { Field, FieldGroup, FieldLabel, FieldDescription } from "./ui/field";
import { SelectGroup } from "./ui/select";
import { SelectField, SelectOption } from "./ui/select-field";
import { Alert, AlertDescription } from "./ui/alert";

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
    <FieldGroup>
      {!supported && (
        <Alert>
          <AlertDescription>
            {t("rules.folder.chooseEnabledImapAccount")}
          </AlertDescription>
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertDescription>
            {t("rules.folder.loadServerFoldersFailed")}
            {error}
          </AlertDescription>
        </Alert>
      )}
      {supported && settings && !folders.length && (
        <Alert>
          <AlertDescription>
            {t("rules.folder.noAvailableFoldersExpand")}
          </AlertDescription>
        </Alert>
      )}
      <Field>
        <FieldLabel htmlFor={`${id}-source`}>
          {t("rules.folder.sourceFolder")}
        </FieldLabel>
        <SelectField
          id={`${id}-source`}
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
        <FieldDescription>{t("rules.folder.scopeHelp")}</FieldDescription>
      </Field>
      <Field>
        <FieldLabel htmlFor={`${id}-target`}>
          {t("rules.folder.destinationFolder")}
        </FieldLabel>
        <SelectField
          id={`${id}-target`}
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
        <FieldDescription>
          {rule.action === "serverMove"
            ? t("rules.folder.moveVerificationSourceRemoved")
            : t("rules.folder.keepMessagesSourceFolder")}
          {t("rules.folder.messagesAlreadyMatchedRule")}
        </FieldDescription>
      </Field>
    </FieldGroup>
  );
}
