export interface Account {
  id: string;
  name: string;
  email: string;
  provider: string;
  protocol: "imap" | "pop3";
  incomingHost: string;
  incomingPort: number;
  incomingTls: "tls" | "starttls";
  smtpHost: string;
  smtpPort: number;
  smtpTls: "tls" | "starttls";
  username: string;
  smtpUsername: string;
  auth: "password" | "oauth";
  oauthClientId: string;
  enabled: boolean;
  saveLocally?: boolean;
  serverRetentionDays?: number | null;
  lastSync: string | null;
  error: string | null;
}
export interface FolderRetention {
  folder: string;
  saveLocally: boolean;
}
export interface RetentionSettings {
  account?: Account;
  defaultSave: boolean;
  folders: RemoteFolder[];
  overrides: FolderRetention[];
  summary?: RetentionSummary;
}
export interface RetentionSummary {
  dataDir: string;
  defaultDataDir?: string;
  known: number;
  saved: number;
  savedBytes: number;
  pending: number;
  failedJobs: number;
  lastSync: string | null;
  receiveError: string | null;
  warning: string | null;
}
export interface Mail {
  parseWarnings?: string[];
  id: string;
  accountId: string;
  accountEmail: string;
  sender: string;
  senderOnBehalfOf?: string;
  recipients: string;
  cc?: string;
  priority?: string;
  subject: string;
  preview: string;
  body: string;
  date: string;
  isRead: boolean;
  starred: boolean;
  tags?: string[];
  remoteTags?: string[];
  localFolder: string;
  trashed: boolean;
  hasAttachments: boolean;
  attachmentMetadataKnown?: boolean;
  headerMetadataKnown?: boolean;
  hash: string;
  size: number;
  savedAt: string;
  savedLocally?: boolean;
  serverDate?: string;
  sourceFolder: string;
  messageId?: string;
  serverMessageId?: string;
  inReplyTo?: string[];
  references?: string[];
  conversationId?: string;
  conversationCount?: number;
}
export interface Condition {
  field: string;
  operator: string;
  value: string;
}
export interface Rule {
  id: string;
  name: string;
  accountId: string;
  enabled: boolean;
  mode: "all" | "any";
  conditions: Condition[];
  actions?: RuleAction[];
  action: string;
  destination: string;
  sourceFolder?: string;
  stop: boolean;
}
export interface RuleAction {
  action: string;
  destination: string;
  sourceFolder: string;
}
export interface Query {
  view: string;
  accountId: string;
  search: string;
  folder: string;
  limit: number;
  unreadOnly: boolean;
  starredOnly?: boolean;
  attachmentsOnly?: boolean;
  excludeSent?: boolean;
  searchField?: string;
  tag?: string;
  remoteFolder?: string;
  remoteFolderTree?: boolean;
  remoteFolderDelimiter?: string;
  listMode?: "conversations" | "messages";
  dateFrom?: string;
  dateBefore?: string;
}
export interface Snapshot {
  accounts: Account[];
  messages: Mail[];
  rules: Rule[];
  folders: string[];
  tags?: string[];
  neteaseTagAccounts?: NeteaseTagAccount[];
  neteaseTags?: NeteaseRemoteTag[];
  neteaseTagPluginState?: NeteaseTagPlugin;
  stats: {
    total: number;
    unread: number;
    saved: number;
    bytes: number;
    indexBytes?: number;
  };
  logs: string[];
  dataDir: string;
  matched: number;
  remoteFolders?: RemoteFolder[];
  remoteFolderUnread?: {
    accountId: string;
    name: string;
    direct: number;
    tree: number;
  }[];
  accountStarredUnread?: { accountId: string; unread: number }[];
}
export interface NeteaseTagAccount {
  accountId: string;
  connected: boolean;
  baseUrl: string;
  lastSync: string;
  lastError: string;
  tagCount: number;
  remoteMailCount: number;
  matchedMailCount: number;
  truncated: boolean;
}
export interface NeteaseRemoteTag {
  accountId: string;
  name: string;
  remoteId?: string;
  color: string;
  groupName: string;
  groupPosition?: number;
  isSystem: boolean;
  isHidden: boolean;
  position: number;
}
export interface NeteaseTagPlugin {
  enabled: boolean;
  localSync: boolean;
  connectedAccounts: number;
  importedTagCount: number;
  importedTags: string[];
}
export interface PgpKeyInfo {
  fingerprint: string;
  keyId: string;
  email: string;
  emails: string[];
  userIds: string[];
  accountId: string;
  isSecret: boolean;
  hasSavedPassphrase: boolean;
  isPassphraseProtected: boolean;
  algorithm: string;
  createdAt: string;
  expiresAt: string;
  expired: boolean;
  revoked: boolean;
  source: string;
  updatedAt: string;
}
export interface PgpImportResult {
  imported: PgpKeyInfo[];
  passphraseRequiredFingerprints: string[];
}
export interface PgpRecipientStatus {
  email: string;
  hasKey: boolean;
  fingerprint: string;
  userId: string;
  expired: boolean;
  revoked: boolean;
  algorithm: string;
}
export interface PgpComposeCheck {
  senderHasSecretKey: boolean;
  senderFingerprint: string;
  senderPassphraseNeeded: boolean;
  recipients: PgpRecipientStatus[];
  allRecipientsReady: boolean;
  missingEmails: string[];
}
export interface PgpMessageInfo {
  encrypted: boolean;
  encryptionState:
    "none" | "decrypted" | "missingKey" | "passphraseRequired" | "failed";
  format: "none" | "pgpMime" | "inlinePgp";
  decryptionKeyFingerprint?: string;
  recipientKeyIds?: string[];
  encryptionError?: string;
  signed: boolean;
  signatureState:
    | "none"
    | "valid"
    | "invalid"
    | "missingKey"
    | "expiredKey"
    | "revokedKey"
    | "error";
  signerFingerprint?: string;
  signerKeyId?: string;
  signerUserId?: string;
  senderMatchesSigner: boolean;
  signatureError?: string;
  hasAttachedPublicKey: boolean;
}
export interface Detail {
  originalHash?: string;
  mail: Mail;
  html: string;
  attachments: {
    index: number;
    name: string;
    size: number;
    mime: string;
    error?: string;
  }[];
  replyTo?: Address[];
  to?: Address[];
  cc?: Address[];
  bcc?: Address[];
  pgp?: PgpMessageInfo | null;
}
export interface MailPage extends Snapshot {
  nextCursor: string | null;
  revision: number;
  reset: boolean;
  bodyCoverage: { known: number; unknown: number };
}
export interface MailNeighbor {
  mail: Mail | null;
  revision: number;
}
export interface QuotedMail {
  kind: "reply" | "forward";
  included: boolean;
  sender: string;
  recipients: string;
  date: string;
  subject: string;
  body: string;
  html: string;
}
export interface MailSignature {
  enabled: boolean;
  useHtml: boolean;
  text: string;
  fileName: string;
  fileText: string;
  fileHtml: string;
}
export interface ComposeSignature {
  accountId: string;
  included: boolean;
  body: string;
  html: string;
}
export interface Compose {
  forwardSource?: { id: string; hash: string };
  externalForwardToken?: string;
  forwardFiles?: ForwardFile[];
  signature?: ComposeSignature | null;
  id: string;
  accountId: string;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  body: string;
  html?: string;
  format?: "plain" | "rich" | "markdown" | "html";
  source?: string;
  attachments: string[];
  quote?: QuotedMail;
  replyAnchorId?: string;
  inReplyTo?: string;
  references?: string[];
  deliveryBody?: string;
  deliveryHtml?: string;
  pgpSign?: boolean;
  pgpEncrypt?: boolean;
  pgpAttachPublicKey?: boolean;
}
export interface ForwardFile {
  id: string;
  name: string;
  mime: string;
  size: number;
  included: boolean;
}
export interface Address {
  name: string;
  email: string;
}
export interface Contact extends Address {
  id: string;
}
export interface OutboxRecord {
  id: string;
  status:
    | "sending"
    | "sent"
    | "failed"
    | "uncertain"
    | "scheduled"
    | "overdue"
    | "paused"
    | "cancelled";
  draft: Compose;
  error: string;
  updatedAt: string;
  archived: boolean;
  scheduledAt?: string;
  sendKind?: "scheduled" | "undo";
  serverCopyAvailable?: boolean;
  serverCopy?: {
    targetLabel?: string;
    origin?: string;
    status: string;
    target: string;
    error: string;
    validity: number;
    uid?: number;
  };
}
export interface Preferences {
  syncIntervalMinutes: number;
  showWorkbench?: boolean;
  aiEnabled?: boolean;
  newMailNotifications?: boolean;
  sendResultNotifications?: boolean;
  doNotDisturb?: boolean;
  proxy?: NetworkProxy | null;
  readingCacheDays?: number;
  readingCacheLimitMb?: number;
  englishQuoteHeader?: boolean;
  neteaseTagPlugin?: boolean;
  neteaseTagLocalSync?: boolean;
}
export interface NetworkProxy {
  name: string;
  kind: "socks5" | "http" | "https";
  host: string;
  port: number;
  username: string;
  directOnFailure: boolean;
}
export interface ReadingCacheStatus {
  entries: number;
  bytes: number;
  limitBytes: number;
  retentionDays: number;
}
export interface ArchiveHealth {
  checked: number;
  healthy: number;
  checkedAt: string;
  problems: { mailId: string; subject: string; error: string }[];
  mode?: "fast" | "deep";
  running?: boolean;
  total?: number;
  completed?: boolean;
  cancelled?: boolean;
  startedAt?: string;
  problemCount?: number;
  error?: string;
}

export interface ArchiveTierRecord {
  id: number;
  time: string;
  action: string;
  moved: number;
  bytes: number;
  error: string;
}

export interface ArchiveTierStatus {
  configured: boolean;
  path: string;
  available: boolean;
  error: string;
  retentionDays: number;
  archivedCount: number;
  archivedBytes: number;
  pendingCount: number;
  pendingBytes: number;
  running: boolean;
  action: string;
  completed: number;
  total: number;
  recent: ArchiveTierRecord[];
}

export interface RemoteFolder {
  accountId: string;
  name: string;
  displayName: string;
  delimiter: string | null;
  selectable: boolean;
  syncError?: string;
  roles?: FolderRole[];
  detectedRoles?: FolderRole[];
}

export type FolderRole =
  | "inbox"
  | "sent"
  | "drafts"
  | "trash"
  | "junk"
  | "archive"
  | "all"
  | "flagged"
  | "important";
export interface FolderMapping {
  role: FolderRole;
  folder: string | null;
}
export interface FolderSettings {
  folders: RemoteFolder[];
  mappings: FolderMapping[];
}

export interface RetentionBudget {
  checkedAt: string;
  dataDir: string;
  availableBytes: number | null;
  diskError: string | null;
  complete: boolean;
  requiredBytes: number | null;
  lowSpace: boolean;
  folders: {
    folder: string;
    displayName: string;
    total: number | null;
    uncached: number | null;
    pending: number | null;
    pendingBytes: number | null;
    conservative: boolean;
    error: string | null;
  }[];
}
