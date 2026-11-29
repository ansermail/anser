import { t } from "@/lib/i18n";
import { useEffect, useRef, useState, type RefObject } from "react";
import { EditorContent, type Editor } from "@tiptap/react";
import type { Transaction } from "@tiptap/pm/state";
import { CellSelection } from "@tiptap/pm/tables";
import { TableOperations, type TableDialogTarget } from "./rich-table-controls";
import { Scaling, RotateCcw } from "lucide-react";
import {
  ContextMenu,
  ContextMenuTrigger,
  ContextMenuContent,
  ContextMenuGroup,
  ContextMenuItem,
} from "./ui/context-menu";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from "./ui/dialog";
import { FieldGroup, Field, FieldLabel, FieldError } from "./ui/field";
import { Input } from "./ui/input";
import { Checkbox } from "./ui/checkbox";
import { Button } from "./ui/button";
import { SelectField, SelectOption } from "./ui/select-field";
import { SelectGroup } from "./ui/select";
import {
  imageDimension,
  resizeImage,
  type ImageTarget,
} from "@/lib/rich-image-size";
import { toast } from "sonner";

export function RichImageControls({
  editor,
  disabled,
  tableDialog,
  onResizeTable,
}: {
  editor: Editor;
  disabled: boolean;
  tableDialog: RefObject<TableDialogTarget | null>;
  onResizeTable: () => void;
}) {
  const [tableMenu, setTableMenu] = useState(false);
  const target = useRef<ImageTarget | null>(null);
  const ratio = useRef(1);
  const dialogOpen = useRef(false);
  const [open, setOpen] = useState(false);
  const [width, setWidth] = useState("");
  const [height, setHeight] = useState("");
  const [locked, setLocked] = useState(true);
  const [natural, setNatural] = useState({ width: 0, height: 0 });
  const [preset, setPreset] = useState("custom");
  const [error, setError] = useState("");
  useEffect(() => {
    const map = ({ transaction }: { transaction: Transaction }) => {
      if (target.current)
        target.current.bookmark = target.current.bookmark.map(
          transaction.mapping,
        );
    };
    editor.on("transaction", map);
    return () => {
      editor.off("transaction", map);
      target.current = null;
    };
  }, [editor]);
  const changeOpen = (value: boolean) => {
    dialogOpen.current = value;
    setOpen(value);
  };
  const apply = (w: number | null, h: number | null) => {
    if (disabled || !resizeImage(editor, target.current, w, h)) {
      setError(t("compose.image.changedUnableEditedClose"));
      return false;
    }
    changeOpen(false);
    return true;
  };
  const changeDimension = (dimension: "width" | "height", text: string) => {
    (dimension === "width" ? setWidth : setHeight)(text);
    const value = imageDimension(text);
    if (locked && value && ratio.current > 0) {
      const other = Math.max(
        1,
        Math.round(
          dimension === "width" ? value / ratio.current : value * ratio.current,
        ),
      );
      (dimension === "width" ? setHeight : setWidth)(String(other));
    }
    setPreset("custom");
    setError("");
  };
  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger asChild disabled={disabled}>
          <EditorContent
            editor={editor}
            onContextMenuCapture={(event) => {
              const element =
                event.target instanceof Element ? event.target : null;
              const image = element?.closest("img[src]");
              const cell = element?.closest("td,th");
              if (
                !element ||
                !editor.view.dom.contains(element) ||
                disabled ||
                !editor.isEditable
              ) {
                event.stopPropagation();
                return;
              }
              if (!(image instanceof HTMLImageElement)) {
                if (cell) {
                  const pos = editor.view.posAtDOM(cell, 0) - 1;
                  const { selection } = editor.state;
                  let selected = false;
                  if (selection instanceof CellSelection)
                    selection.forEachCell((_cell, cellPos) => {
                      if (cellPos === pos) selected = true;
                    });
                  if (!selected) {
                    const click = editor.view.posAtCoords({
                      left: event.clientX,
                      top: event.clientY,
                    });
                    const cellNode = editor.state.doc.nodeAt(pos);
                    const inside =
                      click &&
                      cellNode &&
                      click.pos > pos &&
                      click.pos < pos + cellNode.nodeSize;
                    editor.commands.setTextSelection(
                      inside ? click.pos : pos + 2,
                    );
                  }
                  setTableMenu(true);
                  return;
                }
                // Leave normal text/browser context menus available.
                event.stopPropagation();
                return;
              }
              const pos = editor.view.posAtDOM(image, 0);
              const node = editor.state.doc.nodeAt(pos);
              if (!node || node.type.name !== "image") {
                event.stopPropagation();
                return;
              }
              setTableMenu(false);
              editor.commands.setNodeSelection(pos);
              target.current = {
                bookmark: editor.state.selection.getBookmark(),
                node,
              };
              const declaredWidth = imageDimension(node.attrs.width);
              const declaredHeight = imageDimension(node.attrs.height);
              const w =
                declaredWidth ||
                (declaredHeight && image.naturalHeight && image.naturalWidth
                  ? Math.round(
                      (declaredHeight * image.naturalWidth) /
                        image.naturalHeight,
                    )
                  : 0) ||
                image.naturalWidth ||
                Math.round(image.getBoundingClientRect().width);
              const h =
                declaredHeight ||
                (declaredWidth && image.naturalWidth && image.naturalHeight
                  ? Math.round(
                      (declaredWidth * image.naturalHeight) /
                        image.naturalWidth,
                    )
                  : 0) ||
                image.naturalHeight ||
                Math.round(image.getBoundingClientRect().height);
              setWidth(w ? String(w) : "");
              setHeight(h ? String(h) : "");
              ratio.current = w && h ? w / h : 0;
              setLocked(!!ratio.current);
              setNatural({
                width: image.naturalWidth,
                height: image.naturalHeight,
              });
              setPreset("custom");
              setError("");
            }}
          />
        </ContextMenuTrigger>
        <ContextMenuContent
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            if (
              !dialogOpen.current &&
              !tableDialog.current &&
              !editor.isDestroyed
            )
              editor.commands.focus();
          }}
        >
          {tableMenu ? (
            <TableOperations editor={editor} context onResize={onResizeTable} />
          ) : (
            <ContextMenuGroup>
              <ContextMenuItem
                disabled={disabled}
                onSelect={() => changeOpen(true)}
              >
                <Scaling />
                {t("compose.image.resizeImage")}
              </ContextMenuItem>
              <ContextMenuItem
                disabled={disabled}
                onSelect={() => {
                  if (!apply(null, null))
                    toast.error(t("compose.image.changedSelect"));
                }}
              >
                <RotateCcw />
                {t("compose.image.restoreOriginalSize")}
              </ContextMenuItem>
            </ContextMenuGroup>
          )}
        </ContextMenuContent>
      </ContextMenu>
      <Dialog open={open} onOpenChange={changeOpen}>
        <DialogContent
          className="sm:max-w-sm"
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            if (!editor.isDestroyed) editor.commands.focus();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("compose.image.resizeImage")}</DialogTitle>
            <DialogDescription>
              {t("compose.image.changesDisplaySizeImage")}
            </DialogDescription>
          </DialogHeader>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const w = imageDimension(width),
                h = imageDimension(height);
              if (!w || !h) {
                setError(t("compose.image.enterWidthHeightIntegers"));
                return;
              }
              apply(w, h);
            }}
          >
            <FieldGroup className="gap-4">
              <div className="grid grid-cols-2 gap-3">
                <Field data-invalid={!!error}>
                  <FieldLabel htmlFor="rich-image-width">
                    {t("compose.image.widthPx")}
                  </FieldLabel>
                  <Input
                    id="rich-image-width"
                    type="number"
                    min={1}
                    max={10000}
                    step={1}
                    value={width}
                    disabled={disabled}
                    aria-invalid={!!error}
                    onChange={(event) =>
                      changeDimension("width", event.target.value)
                    }
                  />
                </Field>
                <Field data-invalid={!!error}>
                  <FieldLabel htmlFor="rich-image-height">
                    {t("compose.image.heightPx")}
                  </FieldLabel>
                  <Input
                    id="rich-image-height"
                    type="number"
                    min={1}
                    max={10000}
                    step={1}
                    value={height}
                    disabled={disabled}
                    aria-invalid={!!error}
                    onChange={(event) =>
                      changeDimension("height", event.target.value)
                    }
                  />
                </Field>
              </div>
              <Field orientation="horizontal">
                <Checkbox
                  id="rich-image-proportion"
                  checked={locked}
                  disabled={
                    disabled ||
                    !imageDimension(width) ||
                    !imageDimension(height)
                  }
                  onCheckedChange={(value) => {
                    ratio.current = Number(width) / Number(height);
                    setLocked(value === true);
                  }}
                />
                <FieldLabel htmlFor="rich-image-proportion">
                  {t("compose.image.lockAspectRatio")}
                </FieldLabel>
              </Field>
              <Field>
                <FieldLabel htmlFor="rich-image-scale">
                  {t("compose.image.scaleOriginal")}
                </FieldLabel>
                <SelectField
                  id="rich-image-scale"
                  value={preset}
                  disabled={disabled || !natural.width || !natural.height}
                  onValueChange={(value) => {
                    if (value === "custom") return;
                    const scale = Number(value) / 100;
                    setWidth(
                      String(Math.max(1, Math.round(natural.width * scale))),
                    );
                    setHeight(
                      String(Math.max(1, Math.round(natural.height * scale))),
                    );
                    ratio.current = natural.width / natural.height;
                    setLocked(true);
                    setPreset(value);
                    setError("");
                  }}
                >
                  <SelectGroup>
                    <SelectOption value="custom">
                      {t("compose.image.customSize")}
                    </SelectOption>
                    {[25, 50, 75, 100].map((value) => (
                      <SelectOption key={value} value={value}>
                        {value}%
                      </SelectOption>
                    ))}
                  </SelectGroup>
                </SelectField>
              </Field>
              {error && <FieldError>{error}</FieldError>}
              <DialogFooter>
                <Button
                  type="button"
                  variant="outline"
                  disabled={disabled}
                  onClick={() => apply(null, null)}
                >
                  {t("compose.image.restoreOriginal")}
                </Button>
                <Button type="submit" disabled={disabled}>
                  {t("compose.image.applySize")}
                </Button>
              </DialogFooter>
            </FieldGroup>
          </form>
        </DialogContent>
      </Dialog>
    </>
  );
}
