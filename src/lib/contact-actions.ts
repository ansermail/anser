import { toast } from "sonner";
import { t } from "./i18n";
import { call } from "./api";
import type { Address, Contact } from "./types";

const pending = new Set<string>();

export async function saveContactAddress(address: Address) {
  const key = address.email.toLowerCase();
  if (pending.has(key)) return;
  pending.add(key);
  try {
    const contacts = await call<Contact[]>("list_contacts");
    if (contacts.some((contact) => contact.email.toLowerCase() === key)) {
      toast.info(t("contacts.action.emailAddressAlreadyExists"));
      return;
    }
    await call("save_contact", {
      contact: {
        id: crypto.randomUUID(),
        name: address.name,
        email: address.email,
      },
    });
    toast.success(t("contacts.action.contactSaved"));
  } catch (error) {
    if (/已存在|already exists/i.test(String(error))) {
      toast.info(t("contacts.action.emailAddressAlreadyExists"));
      return;
    }
    toast.error(
      t("contacts.action.saveContactFailed", { value0: String(error) }),
    );
  } finally {
    pending.delete(key);
  }
}
