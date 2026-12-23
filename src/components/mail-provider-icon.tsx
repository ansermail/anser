import { Mail } from "lucide-react";
import exchange from "@/assets/mail-providers/exchange.svg";
import exmail from "@/assets/mail-providers/exmail.png";
import gmail from "@/assets/mail-providers/gmail.svg";
import icloud from "@/assets/mail-providers/icloud.svg";
import microsoft365 from "@/assets/mail-providers/microsoft365.svg";
import netease from "@/assets/mail-providers/netease.png";
import outlook from "@/assets/mail-providers/outlook.svg";
import qq from "@/assets/mail-providers/qq.png";

const providerIcons = new Map([
  ["exchange", exchange],
  ["exmail", exmail],
  ["gmail", gmail],
  ["icloud", icloud],
  ["microsoft365", microsoft365],
  ["netease", netease],
  ["neteaseWork", netease],
  ["outlook", outlook],
  ["qq", qq],
]);

export function MailProviderIcon({ provider }: { provider: string }) {
  const icon = providerIcons.get(provider);
  return (
    <span className="mail-provider-icon" aria-hidden="true">
      {icon ? <img src={icon} alt="" /> : <Mail />}
    </span>
  );
}
