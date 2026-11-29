import { t } from "@/lib/i18n";
import { useScrollFade } from "@/lib/scroll-fade";
import { Fragment } from "react";
import type { Editor } from "@tiptap/core";
import { useEditorState } from "@tiptap/react";
import {
  Heading,
  Type,
  ALargeSmall,
  List,
  Bold,
  Italic,
  Underline,
  Strikethrough,
  Code,
  SquareCode,
  Quote,
  Link,
  Undo2,
  Redo2,
  ImagePlus,
  LoaderCircle,
  Superscript,
  Subscript,
  AlignLeft,
  AlignCenter,
  AlignRight,
  AlignJustify,
  Baseline,
  Highlighter,
  RemoveFormatting,
  Minus,
  MoreHorizontal,
} from "lucide-react";
import { Button } from "./ui/button";
import { Tooltip, TooltipTrigger, TooltipContent } from "./ui/tooltip";
import { Toggle } from "./ui/toggle";
import { Separator } from "./ui/separator";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuCheckboxItem,
  DropdownMenuSub,
  DropdownMenuSubTrigger,
  DropdownMenuSubContent,
  DropdownMenuPortal,
} from "./ui/dropdown-menu";
import { BODY_FONTS, BODY_SIZES } from "@/lib/rich-body";
import { native, isDemo } from "@/lib/api";
import { RichSearch } from "./rich-search";

const colors = [
  {
    get label() {
      return t("compose.toolbar.yellow");
    },
    value: "#fff59d",
  },
  {
    get label() {
      return t("compose.toolbar.green");
    },
    value: "#b9f6ca",
  },
  {
    get label() {
      return t("compose.toolbar.blue");
    },
    value: "#bbdefb",
  },
  {
    get label() {
      return t("compose.toolbar.purple");
    },
    value: "#e1bee7",
  },
  {
    get label() {
      return t("compose.toolbar.pink");
    },
    value: "#f8bbd0",
  },
  {
    get label() {
      return t("compose.toolbar.orange");
    },
    value: "#ffe0b2",
  },
];
const textColors = [
  {
    get label() {
      return t("compose.toolbar.grey");
    },
    value: "#5f6368",
  },
  {
    get label() {
      return t("compose.toolbar.red");
    },
    value: "#c5221f",
  },
  {
    get label() {
      return t("compose.toolbar.orange");
    },
    value: "#b06000",
  },
  {
    get label() {
      return t("compose.toolbar.green");
    },
    value: "#1e7b34",
  },
  {
    get label() {
      return t("compose.toolbar.blue");
    },
    value: "#1a56b0",
  },
  {
    get label() {
      return t("compose.toolbar.purple");
    },
    value: "#7627bb",
  },
  {
    get label() {
      return t("compose.toolbar.pink");
    },
    value: "#a4295a",
  },
];
export function RichToolbar({
  editor,
  disabled,
  imageBusy,
  onImage,
  onLink,
  searchOpen,
  onSearchOpen,
  assistantAction,
  bodyActions,
  tableAction,
}: {
  editor: Editor;
  disabled: boolean;
  imageBusy: boolean;
  onImage: () => void;
  onLink: () => void;
  searchOpen: boolean;
  onSearchOpen: (open: boolean) => void;
  assistantAction?: React.ReactNode;
  bodyActions?: React.ReactNode;
  tableAction?: React.ReactNode;
}) {
  const toolbarScrollFade = useScrollFade("horizontal");
  const state = useEditorState({
    editor,
    selector: ({ editor }) => ({
      color: editor.getAttributes("textStyle").color || "",
      font: editor.getAttributes("textStyle").fontFamily || "default",
      size: editor.getAttributes("textStyle").fontSize || "12pt",
      heading: editor.getAttributes("heading").level || "paragraph",
      list: editor.isActive("taskList")
        ? "task"
        : editor.isActive("bulletList")
          ? "bullet"
          : editor.isActive("orderedList")
            ? "ordered"
            : "none",
      align:
        ["left", "center", "right", "justify"].find((textAlign) =>
          editor.isActive({ textAlign }),
        ) || "left",
      bold: editor.isActive("bold"),
      italic: editor.isActive("italic"),
      underline: editor.isActive("underline"),
      strike: editor.isActive("strike"),
      code: editor.isActive("code"),
      quote: editor.isActive("blockquote"),
      codeBlock: editor.isActive("codeBlock"),
      sup: editor.isActive("superscript"),
      sub: editor.isActive("subscript"),
      link: editor.isActive("link"),
      highlight: editor.isActive("highlight"),
      undo: editor.can().undo(),
      redo: editor.can().redo(),
    }),
  });
  const focus = (event: Event) => {
    event.preventDefault();
    if (
      document.querySelector(
        '[data-slot="dropdown-menu-content"][data-state="open"]',
      )
    )
      return;
    editor.commands.focus();
  };
  const normalizeFont = (font: string) =>
    font.replace(/["']/g, "").replace(/\s+/g, "").toLowerCase();
  const font = BODY_FONTS.find(
    (item) => normalizeFont(item.value) === normalizeFont(state.font),
  );
  const menus = [
    {
      id: "paragraph-type",
      label: t("compose.toolbar.paragraphType"),
      icon: Heading,
      value: String(state.heading),
      options: [
        { value: "paragraph", label: t("common.body") },
        ...[1, 2, 3, 4].map((level) => ({
          value: String(level),
          label: t("compose.toolbar.heading", { value0: level }),
        })),
      ],
      run: (value: string) =>
        value === "paragraph"
          ? editor.chain().focus().setParagraph().run()
          : editor
              .chain()
              .focus()
              .setHeading({ level: Number(value) as 1 | 2 | 3 | 4 })
              .run(),
    },
    {
      id: "font",
      label: t("compose.toolbar.bodyFont"),
      icon: Type,
      value: font?.value || state.font,
      options: [
        { value: "default", label: t("compose.toolbar.defaultFont") },
        ...BODY_FONTS.map((item) => ({
          ...item,
          group: t(item.group),
          label: t(item.label),
        })),
        ...(state.font !== "default" && !font
          ? [{ value: state.font, label: t("compose.toolbar.originalFont") }]
          : []),
      ],
      run: (value: string) =>
        value === "default"
          ? editor.chain().focus().unsetFontFamily().run()
          : editor.chain().focus().setFontFamily(value).run(),
    },
    {
      id: "font-size",
      label: t("compose.toolbar.fontSize"),
      icon: ALargeSmall,
      value: state.size,
      options: [
        ...BODY_SIZES.map((size) => ({
          value: `${size}pt`,
          label: `${size} pt`,
        })),
        ...(!BODY_SIZES.some((size) => `${size}pt` === state.size)
          ? [{ value: state.size, label: state.size }]
          : []),
      ],
      run: (value: string) => editor.chain().focus().setFontSize(value).run(),
    },
    {
      id: "list-type",
      label: t("compose.toolbar.listType"),
      icon: List,
      value: state.list,
      options: [
        { value: "none", label: t("compose.toolbar.normalParagraph") },
        { value: "bullet", label: t("compose.toolbar.bulletedList") },
        { value: "ordered", label: t("compose.toolbar.numberedList") },
        { value: "task", label: t("compose.toolbar.taskList") },
      ],
      run: (value: string) => {
        const chain = editor.chain().focus();
        if (value === "none") chain.clearNodes().run();
        else if (value === "bullet") chain.toggleBulletList().run();
        else if (value === "ordered") chain.toggleOrderedList().run();
        else chain.toggleTaskList().run();
      },
    },
  ];
  const marks = [
    {
      label: t("compose.toolbar.bold"),
      icon: Bold,
      active: state.bold,
      run: () => editor.chain().focus().toggleBold().run(),
    },
    {
      label: t("compose.toolbar.italic"),
      icon: Italic,
      active: state.italic,
      run: () => editor.chain().focus().toggleItalic().run(),
    },
    {
      label: t("compose.toolbar.underline"),
      icon: Underline,
      active: state.underline,
      run: () => editor.chain().focus().toggleUnderline().run(),
    },
    {
      label: t("compose.toolbar.strikethrough"),
      icon: Strikethrough,
      active: state.strike,
      run: () => editor.chain().focus().toggleStrike().run(),
    },
    {
      label: t("compose.toolbar.inlineCode"),
      icon: Code,
      active: state.code,
      run: () => editor.chain().focus().toggleCode().run(),
    },
    {
      label: t("compose.toolbar.blockQuote"),
      icon: Quote,
      active: state.quote,
      run: () => editor.chain().focus().toggleBlockquote().run(),
    },
    {
      label: t("compose.toolbar.codeBlock"),
      icon: SquareCode,
      active: state.codeBlock,
      run: () => editor.chain().focus().toggleCodeBlock().run(),
    },
    {
      label: t("compose.toolbar.superscript"),
      icon: Superscript,
      active: state.sup,
      run: () => editor.chain().focus().toggleSuperscript().run(),
    },
    {
      label: t("compose.toolbar.subscript"),
      icon: Subscript,
      active: state.sub,
      run: () => editor.chain().focus().toggleSubscript().run(),
    },
  ];
  const actions = [
    {
      label: t("compose.toolbar.undoEdit"),
      icon: Undo2,
      blocked: !state.undo,
      run: () => editor.chain().focus().undo().run(),
    },
    {
      label: t("compose.toolbar.redoEdit"),
      icon: Redo2,
      blocked: !state.redo,
      run: () => editor.chain().focus().redo().run(),
    },
  ];
  return (
    <div
      className="format-toolbar"
      role="toolbar"
      aria-label={t("compose.toolbar.bodyFormattingToolbar")}
    >
      <div className="format-toolbar-controls" ref={toolbarScrollFade}>
        <div
          className="flex shrink-0 items-center gap-1"
          role="group"
          aria-label={t("compose.toolbar.editHistory")}
        >
          {actions.map((action) => (
            <Tooltip key={action.label}>
              <TooltipTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  aria-label={action.label}
                  disabled={disabled || action.blocked}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={action.run}
                >
                  <action.icon />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{action.label}</TooltipContent>
            </Tooltip>
          ))}
        </div>
        <Separator
          orientation="vertical"
          className="mx-1 shrink-0 self-center data-[orientation=vertical]:h-5"
        />
        {menus.map((menu) => {
          const current = menu.options.find(
            (option) => option.value === menu.value,
          )?.label;
          return (
            <DropdownMenu modal={false} key={menu.label}>
              <Tooltip>
                <TooltipTrigger asChild>
                  <DropdownMenuTrigger asChild>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-sm"
                      aria-label={menu.label}
                      disabled={disabled}
                    >
                      <menu.icon />
                    </Button>
                  </DropdownMenuTrigger>
                </TooltipTrigger>
                <TooltipContent>
                  {current
                    ? t("common.value", {
                        value0: menu.label,
                        value1: current,
                      })
                    : menu.label}
                </TooltipContent>
              </Tooltip>
              <DropdownMenuContent
                className="rich-format-menu"
                data-format-menu={menu.id}
                align="start"
                onCloseAutoFocus={focus}
              >
                <DropdownMenuRadioGroup
                  value={menu.value}
                  onValueChange={menu.run}
                >
                  {menu.options.map((option, index) => {
                    const group = "group" in option ? option.group : undefined;
                    const previous = menu.options[index - 1];
                    const previousGroup =
                      previous && "group" in previous
                        ? previous.group
                        : undefined;
                    return (
                      <Fragment key={option.value}>
                        {group && group !== previousGroup && (
                          <>
                            <DropdownMenuSeparator />
                            <DropdownMenuLabel>{group}</DropdownMenuLabel>
                          </>
                        )}
                        <DropdownMenuRadioItem value={option.value}>
                          {option.label}
                        </DropdownMenuRadioItem>
                      </Fragment>
                    );
                  })}
                </DropdownMenuRadioGroup>
              </DropdownMenuContent>
            </DropdownMenu>
          );
        })}
        <Separator
          orientation="vertical"
          className="mx-1 shrink-0 self-center data-[orientation=vertical]:h-5"
        />
        <div
          className="flex shrink-0 items-center gap-1"
          role="group"
          aria-label={t("compose.toolbar.textBlockFormatting")}
        >
          {marks.slice(0, 3).map((mark) => (
            <Tooltip key={mark.label}>
              <TooltipTrigger asChild>
                <Toggle
                  size="sm"
                  aria-label={mark.label}
                  pressed={mark.active}
                  disabled={disabled}
                  onMouseDown={(e) => e.preventDefault()}
                  onPressedChange={mark.run}
                >
                  <mark.icon />
                </Toggle>
              </TooltipTrigger>
              <TooltipContent>{mark.label}</TooltipContent>
            </Tooltip>
          ))}
        </div>
        <DropdownMenu modal={false}>
          <Tooltip>
            <TooltipTrigger asChild>
              <DropdownMenuTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t("compose.toolbar.textColor")}
                  aria-pressed={Boolean(state.color)}
                  disabled={disabled}
                >
                  <Baseline
                    style={state.color ? { color: state.color } : undefined}
                  />
                </Button>
              </DropdownMenuTrigger>
            </TooltipTrigger>
            <TooltipContent>{t("compose.toolbar.textColor")}</TooltipContent>
          </Tooltip>
          <DropdownMenuContent
            className="rich-format-menu"
            onCloseAutoFocus={focus}
          >
            <DropdownMenuRadioGroup
              value={state.color || "default"}
              onValueChange={(color) => {
                const chain = editor.chain().focus();
                if (color === "default") chain.unsetColor().run();
                else chain.setColor(color).run();
              }}
            >
              {textColors.map((color) => (
                <DropdownMenuRadioItem key={color.value} value={color.value}>
                  <Baseline style={{ color: color.value }} />
                  {color.label}
                </DropdownMenuRadioItem>
              ))}
              <DropdownMenuRadioItem value="default">
                {t("compose.toolbar.defaultColor")}
              </DropdownMenuRadioItem>
            </DropdownMenuRadioGroup>
          </DropdownMenuContent>
        </DropdownMenu>
        {tableAction}
        <Tooltip>
          <TooltipTrigger asChild>
            <Toggle
              size="sm"
              aria-label={t("compose.editor.insertLink")}
              pressed={state.link}
              disabled={disabled}
              onMouseDown={(e) => e.preventDefault()}
              onPressedChange={onLink}
            >
              <Link />
            </Toggle>
          </TooltipTrigger>
          <TooltipContent>{t("compose.toolbar.insertEditLink")}</TooltipContent>
        </Tooltip>
        <DropdownMenu modal={false}>
          <Tooltip>
            <TooltipTrigger asChild>
              <DropdownMenuTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  disabled={disabled}
                  aria-label={t("compose.toolbar.moreFormatting")}
                >
                  <MoreHorizontal />
                </Button>
              </DropdownMenuTrigger>
            </TooltipTrigger>
            <TooltipContent>
              {t("compose.toolbar.moreFormatting")}
            </TooltipContent>
          </Tooltip>
          <DropdownMenuContent
            className="rich-format-menu"
            align="start"
            onCloseAutoFocus={focus}
          >
            <DropdownMenuGroup>
              <DropdownMenuLabel>
                {t("compose.toolbar.textBlockFormatting")}
              </DropdownMenuLabel>
              {marks.slice(3).map((mark) => (
                <DropdownMenuCheckboxItem
                  key={mark.label}
                  checked={mark.active}
                  onCheckedChange={mark.run}
                >
                  <mark.icon />
                  {mark.label}
                </DropdownMenuCheckboxItem>
              ))}
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuLabel>
              {t("compose.toolbar.paragraphAlignment")}
            </DropdownMenuLabel>
            <DropdownMenuRadioGroup
              value={state.align}
              onValueChange={(value) =>
                editor.chain().focus().setTextAlign(value).run()
              }
            >
              {[
                {
                  value: "left",
                  label: t("compose.toolbar.alignLeft"),
                  icon: AlignLeft,
                },
                {
                  value: "center",
                  label: t("compose.toolbar.alignCenter"),
                  icon: AlignCenter,
                },
                {
                  value: "right",
                  label: t("compose.toolbar.alignRight"),
                  icon: AlignRight,
                },
                {
                  value: "justify",
                  label: t("compose.toolbar.justify"),
                  icon: AlignJustify,
                },
              ].map((align) => (
                <DropdownMenuRadioItem key={align.value} value={align.value}>
                  <align.icon />
                  {align.label}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              <DropdownMenuSub>
                <DropdownMenuSubTrigger>
                  <Highlighter />
                  {t("compose.toolbar.highlightColor")}
                </DropdownMenuSubTrigger>
                <DropdownMenuPortal>
                  <DropdownMenuSubContent className="rich-format-menu">
                    <DropdownMenuGroup>
                      {colors.map((color) => (
                        <DropdownMenuItem
                          key={color.value}
                          onSelect={() =>
                            editor
                              .chain()
                              .focus()
                              .setHighlight({ color: color.value })
                              .run()
                          }
                        >
                          <Highlighter style={{ color: color.value }} />
                          {color.label}
                        </DropdownMenuItem>
                      ))}
                      <DropdownMenuItem
                        onSelect={() =>
                          editor.chain().focus().unsetHighlight().run()
                        }
                      >
                        {t("compose.toolbar.removeHighlight")}
                      </DropdownMenuItem>
                    </DropdownMenuGroup>
                  </DropdownMenuSubContent>
                </DropdownMenuPortal>
              </DropdownMenuSub>
              <DropdownMenuItem
                onSelect={() =>
                  editor.chain().focus().setHorizontalRule().run()
                }
              >
                <Minus />
                {t("compose.toolbar.insertSeparator")}
              </DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() =>
                  editor.chain().focus().unsetAllMarks().clearNodes().run()
                }
              >
                <RemoveFormatting />
                {t("compose.toolbar.clearFormatting")}
              </DropdownMenuItem>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              aria-label={t("compose.toolbar.insertBodyImage")}
              disabled={disabled || imageBusy || !native || isDemo()}
              onClick={onImage}
            >
              {imageBusy ? (
                <LoaderCircle className="animate-spin" />
              ) : (
                <ImagePlus />
              )}
            </Button>
          </TooltipTrigger>
          <TooltipContent>
            {t("compose.toolbar.insertBodyImagePaste")}
          </TooltipContent>
        </Tooltip>
        <RichSearch
          editor={editor}
          disabled={disabled}
          open={searchOpen}
          onOpenChange={onSearchOpen}
        />
        {assistantAction}
      </div>
      {bodyActions}
    </div>
  );
}
