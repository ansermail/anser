import { Copy, Mail, UserPlus } from "lucide-react";
import { cn } from "cn";
import { toast } from "sonner";
import { t, type TranslationKey } from "@/lib/i18n";
import { copyText } from "@/lib/clipboard";
import {
  displayAddress,
  hasAddressName,
  parseAddresses,
} from "@/lib/addresses";
import type { Address } from "@/lib/types";
import { Button } from "./ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "./ui/context-menu";

/** A focusable address chip with the address actions used across reading views. */
export function ContactAddress({
  address,
  text,
  className,
  onComposeAddress,
  onAddContact,
}: {
  address: Address;
  text?: string;
  className?: string;
  onComposeAddress?: (address: Address) => void;
  onAddContact?: (address: Address) => void;
}) {
  const addressLabel = displayAddress(address);
  const label = text ?? addressLabel;
  async function copy(value: string, success: TranslationKey) {
    if (await copyText(value)) toast.success(t(success));
    else toast.error(t("contacts.address.copyEmailAddressFailed"));
  }
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="xs"
          className={cn("contact-address", className)}
          title={label}
          aria-haspopup="menu"
          aria-label={t("contacts.address.emailAddressActions", {
            value0: address.email,
          })}
          onKeyDown={(event) => {
            if (
              event.key !== "ContextMenu" &&
              !(event.shiftKey && event.key === "F10")
            )
              return;
            event.preventDefault();
            const rect = event.currentTarget.getBoundingClientRect();
            event.currentTarget.dispatchEvent(
              new MouseEvent("contextmenu", {
                bubbles: true,
                cancelable: true,
                clientX: rect.left + 4,
                clientY: rect.bottom,
              }),
            );
          }}
        >
          <span className="contact-address-label">{label}</span>
        </Button>
      </ContextMenuTrigger>
      <ContextMenuContent className="contact-address-menu">
        <ContextMenuLabel className="contact-address-menu-label">
          {addressLabel}
        </ContextMenuLabel>
        <ContextMenuSeparator />
        <ContextMenuItem
          disabled={!onComposeAddress}
          onSelect={() => onComposeAddress?.(address)}
        >
          <Mail />
          {t("compose.compose")}
        </ContextMenuItem>
        <ContextMenuItem
          onSelect={() =>
            void copy(address.email, "contacts.address.copiedEmailAddress")
          }
        >
          <Copy />
          {t("contacts.address.copyEmailAddress")}
        </ContextMenuItem>
        {hasAddressName(address) && (
          <ContextMenuItem
            onSelect={() =>
              void copy(addressLabel, "contacts.address.copiedNameEmailAddress")
            }
          >
            <Copy />
            {t("contacts.address.copyNameEmailAddress")}
          </ContextMenuItem>
        )}
        <ContextMenuSeparator />
        <ContextMenuItem
          disabled={!onAddContact}
          onSelect={() => onAddContact?.(address)}
        >
          <UserPlus />
          {t("contacts.addContact")}
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

export function SenderIdentity({
  sender,
  displayName,
  onComposeAddress,
  onAddContact,
}: {
  sender: string;
  displayName?: string;
  onComposeAddress?: (address: Address) => void;
  onAddContact?: (address: Address) => void;
}) {
  const address = parseAddresses(sender)[0];
  if (!address) return <strong title={sender}>{displayName || sender}</strong>;
  const name = displayName || (hasAddressName(address) ? address.name : "");
  return (
    <>
      {name && <strong>{name}</strong>}
      <ContactAddress
        address={address}
        text={address.email}
        className={
          name
            ? "contact-address-start"
            : "contact-address-start sender-address-primary"
        }
        onComposeAddress={onComposeAddress}
        onAddContact={onAddContact}
      />
    </>
  );
}
