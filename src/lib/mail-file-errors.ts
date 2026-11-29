import { t } from "./i18n";
export function mailFileError(code: unknown, opening = false): string {
  switch (code instanceof Error ? code.message : String(code)) {
    case "archiveCleared":
      return t("file.error.importCanceledBecauseLocal");
    case "invalidFile":
      return t("file.error.chooseRegularMailFile");
    case "unreadable":
      return t("file.error.sourceFileFailedRead");
    case "tooLarge":
      return t("file.error.messageExceedsMibLimit");
    case "fileChanged":
      return t("file.error.sourceFileChangedSelect");
    case "invalidMessage":
      return t("file.error.fileNotContainRecognizable");
    case "unsupportedMessage":
      return t("file.error.messageContainsUnsupportedContent");
    case "unsupportedMboxVariant":
      return t("file.error.mboxVariantUsesContent");
    case "budgetExceeded":
      return t("file.error.messageExceedsMimeProcessing");
    case "batchLimit":
      return t("file.error.selectMailFilesTotaling");
    case "invalidFolder":
      return t("file.error.enterLocalFolderName");
    case "accountRemoved":
      return t("file.error.targetAccountRemovedCompleted");
    case "archiveUnavailable":
      return t("file.error.archiveOffline");
    case "noSpace":
      return t("file.error.notEnoughFreeSpace");
    case "archiveWriteFailed":
      return t("file.error.originalFailedSavedArchive");
    case "databaseFailed":
      return t("file.error.importFailedCommittedCompleted");
    case "importBusy":
      return t("file.error.anotherImportRunningWait");
    case "staleImport":
      return t("file.error.importChangedRefreshStatus");
    case "interrupted":
      return t("file.error.importInterruptedSelectUnfinished");
    case "inTrash":
      return t("file.error.alreadyLocalTrashNot");
    default:
      return opening
        ? t("file.error.openMailFileFailed")
        : t("file.error.importFailedContinueRefresh");
  }
}
