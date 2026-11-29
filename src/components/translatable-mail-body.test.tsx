// @vitest-environment jsdom
import { t } from "../lib/i18n";
import { act, useEffect, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { MailSummaryLayer } from "./mail-summary";
import { TranslatableMailBody } from "./translatable-mail-body";
import type { TranslationPart } from "../lib/mail-translation";
const mock = vi.hoisted(() => ({ call: vi.fn(), docs: [] as Document[] }));
vi.mock("../lib/api", () => ({
  call: (...args: unknown[]) => mock.call(...args),
}));
vi.mock("./mail-content", () => ({
  MailContent: ({
    html,
    onDocumentReady,
    statusOverlay,
  }: {
    html: string;
    onDocumentReady: (doc: Document | null) => void;
    statusOverlay: ReactNode;
  }) => {
    useEffect(() => {
      const frame = document.createElement("iframe");
      document.body.append(frame);
      const doc = frame.contentDocument!;
      doc.open();
      doc.write(html);
      doc.close();
      mock.docs.push(doc);
      onDocumentReady(doc);
      return () => {
        onDocumentReady(null);
        frame.remove();
      };
    }, [html, onDocumentReady]);
    return (
      <div>
        邮件正文
        {statusOverlay}
      </div>
    );
  },
}));
let root: Root, host: HTMLElement, actions: HTMLElement;
let pending: ((value: TranslationPart[]) => void) | undefined;
beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  mock.docs = [];
  pending = undefined;
  mock.call.mockReset();
  mock.call.mockImplementation((command: string) => {
    if (command === "get_translation_settings")
      return Promise.resolve({
        baseUrl: "http://localhost/v1",
        model: "test",
        targetLanguage: "zh-CN",
        revision: "r",
        hasApiKey: false,
      });
    if (command === "translate_mail_parts")
      return new Promise((resolve) => {
        pending = resolve;
      });
    return Promise.resolve();
  });
  actions = document.createElement("div");
  actions.innerHTML = "<h1>示例邮件标题</h1>";
  host = document.createElement("div");
  document.body.append(actions, host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  document.body.replaceChildren();
  vi.unstubAllGlobals();
});
async function render(
  html = "<p>Hello <b>world</b></p>",
  onAddWorkItem?: (item: import("../lib/workbench").WorkItem) => void,
  subject = "",
) {
  await act(async () =>
    root.render(
      <MailSummaryLayer>
        <div className="test-mail-scroll">
          <TranslatableMailBody
            html={html}
            mailId="source-mail"
            subject={subject}
            subjectContainer={actions}
            mailDate="2026-11-14T10:00:00+08:00"
            onAddWorkItem={onAddWorkItem}
            body=""
            actionsContainer={actions}
            onOpenLink={() => {}}
          />
        </div>
      </MailSummaryLayer>,
    ),
  );
}
async function click(label: string) {
  await act(async () => {
    [...actions.querySelectorAll("button")]
      .find((b) => b.getAttribute("aria-label") === label)!
      .click();
  });
}
it("never sends text on opening and displays returned plain text below each original paragraph only after clicking", async () => {
  await render();
  expect(mock.call).not.toHaveBeenCalled();
  expect(host.querySelector("button")).toBeNull();
  expect(host.textContent).not.toContain("保留原文，逐段显示译文");
  const button = actions.querySelector('button[aria-label="翻译"]')!;
  expect(button.textContent).toBe("");
  expect(button.querySelector("svg")).not.toBeNull();
  expect(actions.firstElementChild?.tagName).toBe("H1");
  await click("翻译");
  expect(actions.querySelector('button[aria-label="取消翻译"]')).not.toBeNull();
  expect(
    host.querySelector('[data-mail-translation-state="busy"]'),
  ).not.toBeNull();
  expect(host.querySelector('[role="progressbar"]')).toBeNull();
  const args = mock.call.mock.calls.find(
    (c) => c[0] === "translate_mail_parts",
  )![1];
  expect(args.parts).toEqual([
    { id: "p0_t0", text: "Hello " },
    { id: "p0_t1", text: "world" },
  ]);
  await act(async () =>
    pending!(
      args.parts.map((p: TranslationPart) => ({
        id: p.id,
        text: p.id.endsWith("0") ? "你好 " : "世界",
      })),
    ),
  );
  expect(mock.docs[0].body.textContent).toBe("Hello world你好 世界");
  await click("隐藏译文");
  expect(mock.docs[0].body.textContent).toBe("Hello world");
});
it("translates the original subject on request and clears its separate line when hidden", async () => {
  await render("<p>Body text</p>", undefined, "Original subject");
  expect(mock.call).not.toHaveBeenCalled();
  await click("翻译");
  const args = mock.call.mock.calls.find(
    ([command]) => command === "translate_mail_parts",
  )![1];
  expect(args.parts[0]).toEqual({ id: "subject0", text: "Original subject" });
  await act(async () =>
    pending!(
      args.parts.map(({ id }: TranslationPart) => ({
        id,
        text: id === "subject0" ? "主题译文示例" : "正文示例",
      })),
    ),
  );
  expect(actions.querySelector(".mail-subject-translation")?.textContent).toBe(
    "主题译文示例",
  );
  expect(actions.querySelector("h1")?.textContent).toBe("示例邮件标题");
  await click("隐藏译文");
  expect(actions.querySelector(".mail-subject-translation")).toBeNull();
});
it("allows merged inline wording, preserves formatting and restores original DOM", async () => {
  await render("<p>Hello <b>world</b></p><p>Another paragraph</p>");
  const original = mock.docs[0].body.innerHTML;
  await click("翻译");
  await act(async () =>
    pending!([
      { id: "p0_t0", text: "" },
      { id: "p0_t1", text: "你好世界" },
      { id: "p1_t0", text: "另一段" },
    ]),
  );
  expect(host.querySelector('[role="alert"]')).toBeNull();
  expect(
    mock.docs[0].querySelectorAll("[data-anser-translation]"),
  ).toHaveLength(2);
  expect(
    mock.docs[0].querySelector("[data-anser-translation] b")?.textContent,
  ).toBe("你好世界");
  await click("隐藏译文");
  expect(mock.docs[0].body.innerHTML).toBe(original);
});
it("rejects an entirely empty paragraph even when another paragraph has a translation", async () => {
  await render("<p>Hello <b>world</b></p><p>Another paragraph</p>");
  await click("翻译");
  await act(async () =>
    pending!([
      { id: "p0_t0", text: "" },
      { id: "p0_t1", text: " " },
      { id: "p1_t0", text: "另一段" },
    ]),
  );
  expect(
    host.querySelector('[data-mail-translation-state="error"]'),
  ).not.toBeNull();
  expect(mock.docs[0].querySelector("[data-anser-translation]")).toBeNull();
});
it("completes 102 inline pieces across batches, retaining all 51 paragraph translations", async () => {
  mock.call.mockImplementation(
    async (command: string, args: { parts: TranslationPart[] }) => {
      if (command === "get_translation_settings")
        return { targetLanguage: "zh-CN", revision: "r" };
      if (command === "translate_mail_parts")
        return args.parts.map((p) => ({
          id: p.id,
          text: p.id.endsWith("_t0") ? "" : "完整译文",
        }));
    },
  );
  await render(
    Array.from({ length: 51 }, () => "<p>Hello <b>world</b></p>").join(""),
  );
  await click("翻译");
  expect(
    mock.call.mock.calls
      .filter((c) => c[0] === "translate_mail_parts")
      .map((c) => c[1].parts.length),
  ).toEqual([64, 38]);
  expect(
    mock.docs[0].querySelectorAll("[data-anser-translation]"),
  ).toHaveLength(51);
  expect(host.querySelector('[role="alert"]')).toBeNull();
  expect(actions.querySelector('[aria-label="隐藏译文"]')).not.toBeNull();
});
it("cancels on mail replacement and discards a late result instead of changing either the next or old mail", async () => {
  await render();
  await click("翻译");
  const resolve = pending!;
  const args = mock.call.mock.calls.find(
    (c) => c[0] === "translate_mail_parts",
  )![1];
  const old = mock.docs[0].querySelector("p")!;
  await render("<p>Next mail</p>");
  expect(mock.call).toHaveBeenCalledWith("cancel_translation", {
    requestId: args.requestId,
  });
  await act(async () =>
    resolve(
      args.parts.map((p: TranslationPart) => ({ ...p, text: "迟到译文" })),
    ),
  );
  expect(old.textContent).toBe("Hello world");
  expect(mock.docs.at(-1)!.body.textContent).toBe("Next mail");
  expect(host.textContent).not.toContain("迟到译文");
});
it("cancels pending work after configuration changes and rejects malformed paragraph output", async () => {
  await render();
  await click("翻译");
  const late = pending!;
  await act(async () =>
    window.dispatchEvent(new Event("anser-translation-config-changed")),
  );
  await act(async () => late([{ id: "p0_t0", text: "late" }]));
  expect(mock.docs[0].querySelector("[data-anser-translation]")).toBeNull();
  await click("翻译");
  await act(async () =>
    pending!([{ id: "wrong", text: "<script>bad()</script>" }]),
  );
  expect(host.textContent).toContain("全部文字片段");
  expect(mock.docs[0].querySelector("[data-anser-translation]")).toBeNull();
});

it("translates plain-text paragraphs without including surrounding application text", async () => {
  const outside = document.createElement("div");
  outside.textContent = "Private account address must stay local";
  document.body.append(outside);
  await act(async () =>
    root.render(
      <TranslatableMailBody
        html=""
        body={"Hello world\n\nSecond paragraph"}
        actionsContainer={actions}
        onOpenLink={() => {}}
      />,
    ),
  );
  expect(host.querySelector(".message-body")?.textContent).toBe(
    "Hello world\n\nSecond paragraph",
  );
  expect(
    [...host.querySelectorAll(".message-body > p")].map((p) => p.textContent),
  ).toEqual(["Hello world", "Second paragraph"]);
  expect(
    host.querySelector(".message-body > p")?.classList.contains("m-0"),
  ).toBe(false);
  await click("翻译");
  const args = mock.call.mock.calls.find(
    (c) => c[0] === "translate_mail_parts",
  )![1];
  expect(args.parts).toEqual([
    { id: "p0_t0", text: "Hello world" },
    { id: "p1_t0", text: "Second paragraph" },
  ]);
  await act(async () =>
    pending!(
      args.parts.map((p: TranslationPart) => ({ ...p, text: "中文段落" })),
    ),
  );
  expect(host.querySelectorAll("[data-anser-translation]")).toHaveLength(2);
  expect(outside.textContent).toBe("Private account address must stay local");
});

it("keeps icon-only cancel, retry and hide actions working without applying cancelled output", async () => {
  await render("<p>Hello</p>");
  await click("翻译");
  const late = pending!;
  const args = mock.call.mock.calls.find(
    (c) => c[0] === "translate_mail_parts",
  )![1];
  await click("取消翻译");
  expect(mock.call).toHaveBeenCalledWith("cancel_translation", {
    requestId: args.requestId,
  });
  expect(host.textContent).toContain("翻译已取消");
  expect(host.querySelector('[data-mail-translation-state="busy"]')).toBeNull();
  expect(
    host.querySelector('[data-mail-translation-state="error"]'),
  ).not.toBeNull();
  await click("重试翻译");
  const current = pending!;
  await act(async () => late([{ id: "p0_t0", text: "迟到译文" }]));
  expect(mock.docs[0].querySelector("[data-anser-translation]")).toBeNull();
  await act(async () => current([{ id: "p0_t0", text: "你好" }]));
  expect(mock.docs[0].body.textContent).toBe("Hello你好");
  expect(actions.querySelectorAll("button")).toHaveLength(2);
  expect(
    actions.querySelector('button[aria-label="生成邮件摘要"]'),
  ).not.toBeNull();
  expect(actions.querySelector("button")?.textContent).toBe("");
  await click("隐藏译文");
  expect(mock.docs[0].body.textContent).toBe("Hello");
  expect(actions.querySelector('button[aria-label="翻译"]')).not.toBeNull();
});

it("removes title actions on unmount and cancels their pending translation", async () => {
  await render("<p>Hello</p>");
  await click("翻译");
  const late = pending!;
  await act(async () => root.render(null));
  expect(actions.querySelector("button")).toBeNull();
  expect(mock.call).toHaveBeenCalledWith(
    "cancel_translation",
    expect.any(Object),
  );
  await act(async () => late([{ id: "p0_t0", text: "迟到译文" }]));
  expect(actions.textContent).toBe("示例邮件标题");
});

it("summarizes only the selected message, reopens a cached result and ignores late replies", async () => {
  const get = mock.call.getMockImplementation()!;
  let resolveSummary!: (value: {
    conclusion: string;
    points: string[];
    reminders: {
      title: string;
      date: string;
      time: string;
      evidence: string;
    }[];
  }) => void;
  vi.stubGlobal("crypto", {
    randomUUID: () => "a07f33e0-36fe-475a-8955-f118542a88ab",
  });
  try {
    mock.call.mockImplementation((command, args) => {
      if (command === "get_translation_settings")
        return Promise.resolve({
          baseUrl: "http://localhost/v1",
          model: "test",
          targetLanguage: "en",
          revision: "r",
          hasApiKey: false,
        });
      if (command === "run_mail_ai")
        return new Promise((resolve) => {
          expect(args.input).toEqual({
            kind: "summary",
            body: "Project deadline",
            language: "en",
            reference: "2026-11-14T10:00:00+08:00",
          });
          resolveSummary = resolve;
        });
      return get(command, args);
    });
    const add = vi.fn();
    await render("<p>Project deadline</p>", add);
    expect(mock.call).not.toHaveBeenCalled();
    await click("生成邮件摘要");
    await act(async () =>
      resolveSummary({
        conclusion: "Project due Friday",
        points: [],
        reminders: [
          {
            title: "Project deadline",
            date: "2026-11-20",
            time: "",
            evidence: "Project deadline",
          },
        ],
      }),
    );
    expect(host.textContent).toContain("Project due Friday");
    const collapse = host.querySelector<HTMLButtonElement>(
      `button[aria-label="${t("reader.summary.collapseSummary")}"]`,
    )!;
    await act(async () => collapse.click());
    expect(host.textContent).not.toContain("Project due Friday");
    const collapsed = host.querySelector<HTMLButtonElement>(
      `button[aria-label="${t("reader.summary.showSummary")}"]`,
    )!;
    expect(document.activeElement).toBe(collapsed);
    await act(async () => collapsed.click());
    expect(host.textContent).toContain("Project due Friday");
    expect(host.textContent).toContain(t("reader.summary.emailReminders"));
    expect(
      host.querySelector(".test-mail-scroll .mail-summary-result"),
    ).toBeNull();
    const addButton = host.querySelector<HTMLButtonElement>(
      `.mail-summary-layer button[aria-label="${t("reader.summary.addCalendar")}"]`,
    )!;
    expect(add).not.toHaveBeenCalled();
    await act(async () => addButton.click());
    expect(add).toHaveBeenCalledWith(
      expect.objectContaining({
        mailId: "source-mail",
        date: "2026-11-20",
        time: "",
        notes: "Project deadline",
      }),
    );
    expect(document.activeElement).toBe(
      host.querySelector(
        `button[aria-label="${t("reader.summary.collapseSummary")}"]`,
      ),
    );
    const close = host.querySelector(
      '.mail-summary-result button[aria-label="' + t("common.close") + '"]',
    ) as HTMLButtonElement;
    await act(async () => close.click());
    expect(document.activeElement).toBe(
      actions.querySelector('button[aria-label="生成邮件摘要"]'),
    );
    await click("生成邮件摘要");
    expect(
      mock.call.mock.calls.filter(([name]) => name === "run_mail_ai"),
    ).toHaveLength(1);
    await act(async () =>
      window.dispatchEvent(new Event("anser-translation-config-changed")),
    );
    await click("生成邮件摘要");
    await act(async () => root.render(null));
    await act(async () =>
      resolveSummary({ conclusion: "Late result", points: [], reminders: [] }),
    );
    expect(host.textContent).not.toContain("Late result");
    expect(mock.call).toHaveBeenCalledWith(
      "cancel_translation",
      expect.any(Object),
    );
  } finally {
    vi.unstubAllGlobals();
  }
});
