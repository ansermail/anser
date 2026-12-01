import { useEffect, useState } from "react";
import { ArrowLeft } from "lucide-react";
import { Button } from "@/components/ui/button";
import zh from "@/locales/legal.zh-CN.json";
import en from "@/locales/legal.en.json";

const base = import.meta.env.BASE_URL;
const repository = "https://github.com/ansermail/anser";

export type LegalKind = "privacy" | "terms";

export function LegalPage({ kind }: { kind: LegalKind }) {
  const [language, setLanguage] = useState<"zh-CN" | "en">(() => {
    try {
      return localStorage.getItem("anser-site-language") === "en"
        ? "en"
        : "zh-CN";
    } catch {
      return "zh-CN";
    }
  });
  const copy = language === "en" ? en : zh;
  const title = kind === "terms" ? copy.termsTitle : copy.privacyTitle;
  const intro = kind === "terms" ? copy.termsIntro : copy.privacyIntro;
  const sections = kind === "terms" ? copy.termsSections : copy.privacySections;
  useEffect(() => {
    document.documentElement.lang = language;
    document.title =
      language === "en" ? `${title} · Anser` : `${title} · 雁信 Anser`;
  }, [language, title]);
  const switchLanguage = () => {
    const next = language === "en" ? "zh-CN" : "en";
    setLanguage(next);
    try {
      localStorage.setItem("anser-site-language", next);
    } catch {
      /* Private browsing keeps the choice in memory. */
    }
  };
  return (
    <div className="anser-site legal-site">
      <header className="site-container site-header site-legal-header">
        <a href={base} className="site-brand">
          <img
            src={`${base}app-icon.png`}
            width={42}
            height={42}
            alt={language === "en" ? "Anser app icon" : "雁信应用图标"}
          />
          <span>
            {language === "en" ? "Anser" : "雁信"}
            <small className="site-wordmark">
              {language === "en" ? "Mail, in order." : "邮件，自在有序。"}
            </small>
          </span>
        </a>
        <div className="site-legal-actions">
          <a href={base} className="site-legal-back">
            <ArrowLeft size={15} />
            {copy.back}
          </a>
          <Button variant="ghost" size="sm" onClick={switchLanguage}>
            {copy.language}
          </Button>
        </div>
      </header>
      <main className="site-container site-legal">
        <p className="site-legal-eyebrow">
          {language === "en" ? "LEGAL" : "法律条款"}
        </p>
        <h1>{title}</h1>
        <p className="site-legal-meta">{copy.updated}</p>
        <p className="site-legal-intro">{intro}</p>
        {sections.map((section) => (
          <section key={section.heading}>
            <h2>{section.heading}</h2>
            {section.body.map((paragraph) => (
              <p key={paragraph}>{paragraph}</p>
            ))}
          </section>
        ))}
        <p className="site-legal-contact">{copy.contact}</p>
      </main>
      <footer className="site-container site-legal-footer">
        <span>© {new Date().getFullYear()} Anser</span>
        <div>
          <a href={`${base}privacy/`}>{copy.privacyTitle}</a>
          <a href={`${base}terms/`}>{copy.termsTitle}</a>
          <a href={repository} target="_blank" rel="noreferrer">
            GitHub
          </a>
        </div>
      </footer>
    </div>
  );
}
