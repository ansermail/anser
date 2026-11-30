import type { NeteaseRemoteTag } from "./types";

// Match SQLite's NOCASE collation, which folds ASCII characters only.
const foldTagName = (name: string) =>
  name.replace(/[A-Z]/g, (letter) => letter.toLowerCase());

export function findMailTag(tags: readonly string[], name: string) {
  const key = foldTagName(name.trim());
  return tags.find((tag) => foldTagName(tag) === key);
}

export function mailTagNames(mail: { tags?: string[]; remoteTags?: string[] }) {
  const names: string[] = [];
  for (const tag of [...(mail.tags || []), ...(mail.remoteTags || [])]) {
    if (!findMailTag(names, tag)) names.push(tag);
  }
  return names;
}

export interface RemoteTagGroup {
  name: string;
  position: number;
  tags: NeteaseRemoteTag[];
}

export function groupRemoteTags(
  tags: readonly NeteaseRemoteTag[],
  fallbackName: string,
): RemoteTagGroup[] {
  const groups = new Map<string, RemoteTagGroup>();
  for (const tag of tags) {
    const name = tag.groupName?.trim() || fallbackName;
    const position = tag.groupPosition ?? 0;
    const group = groups.get(name);
    if (group) {
      group.tags.push(tag);
      group.position = Math.min(group.position, position);
    } else {
      groups.set(name, { name, position, tags: [tag] });
    }
  }
  return [...groups.values()]
    .sort((a, b) => a.position - b.position || a.name.localeCompare(b.name))
    .map((group) => ({
      ...group,
      tags: group.tags.sort((a, b) => (a.position ?? 0) - (b.position ?? 0)),
    }));
}
