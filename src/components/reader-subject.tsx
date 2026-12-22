import { useId, useLayoutEffect, useRef, useState } from "react";
import { ChevronDown, ChevronUp } from "lucide-react";
import { t } from "@/lib/i18n";
import { Button } from "./ui/button";

export function ReaderSubject({ subject }: { subject: string }) {
  const id = useId();
  const title = useRef<HTMLHeadingElement>(null);
  const [expanded, setExpanded] = useState(false);
  const [overflow, setOverflow] = useState(false);
  useLayoutEffect(() => {
    const el = title.current;
    if (!el || expanded) return;
    const measure = () => setOverflow(el.scrollHeight > el.clientHeight + 1);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [expanded, subject]);
  const action = expanded
    ? t("reader.subject.collapse")
    : t("reader.subject.expand");
  return (
    <>
      <h1
        ref={title}
        id={id}
        className={expanded ? undefined : "reader-subject-clamped"}
      >
        {subject}
      </h1>
      {(overflow || expanded) && (
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-expanded={expanded}
          aria-controls={id}
          aria-label={action}
          title={action}
          onClick={() => setExpanded(!expanded)}
        >
          {expanded ? <ChevronUp /> : <ChevronDown />}
        </Button>
      )}
    </>
  );
}
