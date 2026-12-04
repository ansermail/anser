import { t } from "./i18n";
// Build-time replacement for native APIs in the public static preview.
export function isTauri() {
  return false;
}
export async function invoke<T = never>(): Promise<T> {
  throw new Error(t("demo.desktopFeaturesUnavailableWeb"));
}
export class Channel<T> {
  onmessage?: (message: T) => void;
}
export async function listen() {
  return () => {};
}
export function getCurrentWebview() {
  return { onDragDropEvent: async () => () => {} };
}
export enum BundleType {
  App = "app",
  AppImage = "appimage",
  Deb = "deb",
  Msi = "msi",
  Nsis = "nsis",
  Rpm = "rpm",
}
export async function getBundleType() {
  return BundleType.App;
}
export async function getVersion() {
  return t("demo.pagePreview");
}
export async function check() {
  return null;
}
export async function open() {
  return null;
}
export async function save() {
  return null;
}
