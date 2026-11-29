import { t } from "@/lib/i18n";
import { useId } from "react";
import { Paperclip, Send, SlidersHorizontal, Star } from "lucide-react";
import type { Query } from "@/lib/types";
import { Button } from "./ui/button";
import { Checkbox } from "./ui/checkbox";
import {
  Field,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "./ui/field";
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
} from "./ui/popover";
import { SelectGroup } from "./ui/select";
import { SelectField, SelectOption } from "./ui/select-field";
import { Separator } from "./ui/separator";
import { MailDateFilter } from "./mail-date-filter";

type Filters = Pick<
  Query,
  | "starredOnly"
  | "attachmentsOnly"
  | "excludeSent"
  | "searchField"
  | "dateFrom"
  | "dateBefore"
>;

export function MailFilters({
  query,
  onChange,
  open,
  onOpenChange,
  excludeSentAvailable = true,
}: {
  query: Filters;
  onChange: (filters: Partial<Filters>) => void;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  excludeSentAvailable?: boolean;
}) {
  const id = useId();
  const excludeSent = query.excludeSent !== false;
  const active = !!(
    query.starredOnly ||
    query.attachmentsOnly ||
    !excludeSent ||
    query.searchField ||
    query.dateFrom ||
    query.dateBefore
  );
  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <Button
          variant={active ? "secondary" : "ghost"}
          size="icon-lg"
          aria-label={t("mail.filter.mail")}
          title={active ? t("mail.filter.mailActive") : t("mail.filter.mail")}
        >
          <SlidersHorizontal />
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        className="w-80 max-h-[var(--radix-popover-content-available-height)] overflow-y-auto"
        aria-labelledby={`${id}-title`}
      >
        <FieldGroup className="gap-4">
          <PopoverHeader>
            <PopoverTitle id={`${id}-title`}>
              {t("mail.filter.mailFilters")}
            </PopoverTitle>
            <PopoverDescription>
              {t("mail.filter.selectedConditionsApplyTogether")}
            </PopoverDescription>
          </PopoverHeader>
          <FieldSet>
            <FieldLegend className="sr-only">
              {t("mail.filter.conditions")}
            </FieldLegend>
            <FieldGroup data-slot="checkbox-group">
              <Field orientation="horizontal">
                <Checkbox
                  id={`${id}-star`}
                  checked={!!query.starredOnly}
                  onCheckedChange={(checked) =>
                    onChange({ starredOnly: checked === true })
                  }
                />
                <FieldLabel htmlFor={`${id}-star`}>
                  <Star className="size-4" />
                  {t("common.starredMail")}
                </FieldLabel>
              </Field>
              <Field orientation="horizontal">
                <Checkbox
                  id={`${id}-attachment`}
                  checked={!!query.attachmentsOnly}
                  onCheckedChange={(checked) =>
                    onChange({ attachmentsOnly: checked === true })
                  }
                />
                <FieldLabel htmlFor={`${id}-attachment`}>
                  <Paperclip className="size-4" />
                  {t("common.attachments")}
                </FieldLabel>
              </Field>
              <Field orientation="horizontal">
                <Checkbox
                  id={`${id}-exclude-sent`}
                  checked={excludeSentAvailable && excludeSent}
                  disabled={!excludeSentAvailable}
                  onCheckedChange={(checked) =>
                    onChange({ excludeSent: checked === true })
                  }
                />
                <FieldLabel htmlFor={`${id}-exclude-sent`}>
                  <Send className="size-4" />
                  {t("mail.filter.excludeSentMail")}
                </FieldLabel>
              </Field>
              {!excludeSentAvailable && (
                <p className="text-xs text-muted-foreground">
                  {t("mail.filter.sentMessagesRemainVisible")}
                </p>
              )}
            </FieldGroup>
          </FieldSet>
          <Separator />
          <Field>
            <FieldLabel htmlFor={`${id}-search`}>
              {t("mail.filter.searchField")}
            </FieldLabel>
            <SelectField
              id={`${id}-search`}
              aria-label={t("mail.filter.searchField")}
              value={query.searchField || ""}
              onValueChange={(searchField) => onChange({ searchField })}
            >
              <SelectGroup>
                {[
                  ["", t("mail.filter.fields")],
                  ["subject", t("common.subject")],
                  ["sender", t("common.from")],
                  ["recipients", t("mail.field.to")],
                  ["body", t("common.body")],
                ].map(([value, label]) => (
                  <SelectOption value={value} key={value}>
                    {label}
                  </SelectOption>
                ))}
              </SelectGroup>
            </SelectField>
          </Field>
          <Field>
            <FieldLabel htmlFor={`${id}-date`}>
              {t("common.date.range")}
            </FieldLabel>
            <MailDateFilter
              id={`${id}-date`}
              placeholder={t("mail.dateFilter.time")}
              dateFrom={query.dateFrom}
              dateBefore={query.dateBefore}
              onChange={onChange}
            />
          </Field>
        </FieldGroup>
      </PopoverContent>
    </Popover>
  );
}
