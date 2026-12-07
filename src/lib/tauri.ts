import { invoke, Channel } from "@tauri-apps/api/core";
import { getVersion as getTauriAppVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  confirm as confirmDialog,
  open as openDialog,
  save as saveDialog,
} from "@tauri-apps/plugin-dialog";
import type { ConfirmDialogOptions } from "@tauri-apps/plugin-dialog";
import { exists, readFile, stat, writeFile, writeTextFile } from "@tauri-apps/plugin-fs";
import { openUrl } from "@tauri-apps/plugin-opener";
import { documentDir, homeDir } from "@tauri-apps/api/path";
import { isMacPlatform, isWindowsPlatform } from "./platform";
import i18next from "../i18n/config";
import {
  CREDENTIAL_UNLOCK_REQUIRED_EVENT,
  isCredentialUnlockRequiredError,
  notifyCredentialUnlockRequired as dispatchCredentialUnlockRequired,
} from "./credentialUnlock";
import type {
  AppearanceSettings,
  AiProviderSettings,
  AppBootstrap,
  AppModeInfo,
  CreatedPortableCopy,
  AppLauncherLaunchMode,
  AppLauncherSettings,
  ConfigureEncryptedFileSecretStoreRequest,
  ConfigureEncryptedFileSecretStoreResult,
  ChangeEncryptedFileSecretStorePasswordRequest,
  CredentialSettings,
  CredentialSecretStoreStatus,
  Connection,
  ConnectionPasswordCredentialEntry,
  ConnectionPasswordCredentialUsage,
  ConnectionFolder,
  ConnectionTree,
  CustomFont,
  DashboardSettings,
  DatabaseBackupInfo,
  FileBrowserViewOptions,
  FtpConnectionOptions,
  GeneralSettings,
  Site,
  SiteFilter,
  ItopsTransport,
  Rack,
  ServerRoom,
  RackItem,
  RackItemKind,
  RackItemMetadata,
  RunScope,
  ResolvedHost,
  HostKind,
  HostImportResult,
  HostExecutionConfig,
  SiteHost,
  RoomIconEntry,
  BatchTask,
  ItopsTask,
  RunHistoryEntry,
  HostUsageSnapshot,
  ImportedDatabaseSnapshot,
  LaunchPath,
  SelectiveExportInfo,
  SelectiveImportResult,
  SelectiveManifest,
  CreateConnectionFolderRequest,
  CreateConnectionRequest,
  DuplicateConnectionRequest,
  KeychainStatus,
  MoveConnectionFolderRequest,
  MoveConnectionRequest,
  PerformanceSnapshot,
  PreparedAppLauncherEntry,
  CloudStorageOptions,
  RenameConnectionFolderRequest,
  RenameConnectionRequest,
  RdpSettings,
  SecretPresence,
  SecretReferenceRequest,
  StoredCredentialSummary,
  SftpSettings,
  ScreenshotSettings,
  SshSettings,
  SystemAccentColor,
  SystemFont,
  StoreSecretRequest,
  SystemPerformanceCountersSnapshot,
  DeleteStoredCredentialRequest,
  TerminalSettings,
  UpdateConnectionRequest,
  UrlCredentialSummary,
  UrlDataPartitionSummary,
  UrlSettings,
  VncSettings,
  Workspace,
  CreateWorkspaceRequest,
  RenameWorkspaceRequest,
  ReorderWorkspacesRequest,
} from "../types";
import type {
  DashboardCustomWidget,
  DashboardLoadState,
  DashboardView,
  DashboardWidgetInstance,
  DashboardBackground,
  CustomWidgetPatch,
  InstancePatch,
  LayoutEntry,
  ViewPatch,
  WidgetKind,
  WidgetPreset,
  AccentName,
  IconName,
  GridDensity,
} from "../modules/dashboard/types";
import type {
  AiCodingUsageProvider,
  AiCodingUsageProviderState,
  AiCodingUsageState,
} from "../modules/dashboard/widgets/builtin/ai-coding-usage/types";
import type { PcInfoSnapshot } from "../modules/dashboard/widgets/builtin/pc-info/types";
import type {
  ApplyNetworkProfileRequest,
  NetworkProfilesSnapshot,
} from "../modules/dashboard/widgets/builtin/network-profiles/types";
import type {
  CustomModuleCatalogEntry,
  CustomModulePackageReview,
  CustomModuleSessionStarted,
  InstalledCustomModule,
  StartCustomModuleRequest,
} from "../modules/custom-modules/types";
import type {
  GitChangedFile,
  GitCommit,
  GitDetect,
  GitDiffLine,
  GitOverview,
  GitStatus,
  GitWorktree,
} from "../modules/git/gitTypes";

type BrowserFileHandle = {
  createWritable: () => Promise<{
    close: () => Promise<void>;
    write: (contents: string) => Promise<void>;
  }>;
};

type BrowserSavePicker = (options: {
  suggestedName: string;
  types: Array<{
    accept: Record<string, string[]>;
    description: string;
  }>;
}) => Promise<BrowserFileHandle>;

type WindowWithSavePicker = Window & {
  showSaveFilePicker?: BrowserSavePicker;
};

export interface StartTerminalSessionRequest {
  sessionId?: string;
  title: string;
  type: "local" | "ssh" | "telnet" | "serial";
  host: string;
  user: string;
  url?: string;
  port?: number;
  keyPath?: string;
  proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
  sshCompression?: boolean;
  sshOldProtocols?: boolean;
  authMethod?: "keyFile" | "password" | "agent";
  secretOwnerId?: string;
  passphraseOwnerId?: string;
  shell?: string;
  serialLine?: string;
  serialSpeed?: number;
  initialDirectory?: string;
  environmentVariables?: Array<{
    name: string;
    value: string;
    source: "literal" | "cliAccount";
  }>;
  cols?: number;
  pixelHeight?: number;
  pixelWidth?: number;
  rows?: number;
  useTmux?: boolean;
  tmuxSessionId?: string;
  usePsmux?: boolean;
  psmuxSessionId?: string;
  sshBufferLines?: number;
  textEncoding?: string;
}

// Also emitted as terminal-session-ready after native SSH authentication and
// channel setup, including when the start command returned before a prompt.
export interface TerminalSessionStarted {
  sessionId: string;
  // The input handle exists, but native SSH authentication/setup is incomplete.
  startupPending?: boolean;
  terminalReadyMs?: number;
  x11ForwardingStatus?: "enabled" | "rejected";
}

export interface TerminalOutput {
  sessionId: string;
  data: string;
}

export interface TerminalSessionEnded {
  sessionId: string;
}

export interface TerminalRecordingInfo {
  sessionId: string;
  connectionId: string;
  connectionName: string;
  startedAtMillis: number;
  path: string;
}

export interface TerminalRecordingEntry {
  fileName: string;
  path: string;
  sizeBytes: number;
  modifiedAtMillis?: number;
  startedAtMillis?: number;
  durationMillis?: number;
  connectionIdFragment: string;
  connectionFolderLabel: string;
  aiSummary?: string;
  aiSummaryPreview?: string;
  aiSummaryModel?: string;
}

export interface TerminalRecordingSummaryInput {
  sample: string;
  preview: string;
  totalLines: number;
  sampledLines: number;
}

export interface ExportTerminalRecordingsResult {
  destination: string;
  count: number;
}

export interface TmuxSession {
  id: string;
  attached: boolean;
  windows: number;
  created?: number;
  lastAttached?: number;
  path?: string;
  internalId?: string;
}

export interface RemoteLoopbackPort {
  port: number;
  address: string;
}

export interface DetectedRemoteOs {
  id?: string | null;
  idLike?: string | null;
  kernel?: string | null;
  model?: string | null;
  app?: string | null;
}

export interface SshPortForwardStarted {
  forwardId: string;
  localPort: number;
  remotePort: number;
  destHost: string;
  url: string;
}

export interface StartSftpSessionRequest {
  sessionId?: string;
  title: string;
  host: string;
  user: string;
  url?: string;
  port?: number;
  keyPath?: string;
  proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
  authMethod?: "keyFile" | "password" | "agent";
  secretOwnerId?: string;
  password?: string;
  passphraseOwnerId?: string;
  path?: string;
  sshCompression?: boolean;
  sshOldProtocols?: boolean;
}

export interface SftpDirectoryEntry {
  name: string;
  kind: "file" | "folder" | "symlink" | "other";
  size?: number;
  modified?: number;
  accessed?: number;
  permissions?: number;
  uid?: number;
  user?: string;
  gid?: number;
  group?: string;
}

export interface SftpDirectoryListing {
  sessionId: string;
  path: string;
  entries: SftpDirectoryEntry[];
  /**
   * Set by providers whose directory listing is paged (object storage). True
   * means the listing may be incomplete, so the browser can say so instead of
   * silently hiding entries.
   */
  truncated?: boolean;
}

export type SftpSessionStarted = SftpDirectoryListing;

export interface LocalDirectoryEntry {
  name: string;
  kind: "file" | "folder" | "symlink" | "other";
  size?: number;
  modified?: number;
}

export interface LocalDirectoryListing {
  path: string;
  entries: LocalDirectoryEntry[];
}

export type FolderCompareStatus = "same" | "different" | "left-only" | "right-only";

export interface FolderCompareSide {
  size?: number;
  modified?: number;
}

export interface FolderCompareRow {
  /** Forward-slash relative path from the compared roots, e.g. "src/main.rs". */
  relativePath: string;
  name: string;
  depth: number;
  isDir: boolean;
  status: FolderCompareStatus;
  left?: FolderCompareSide;
  right?: FolderCompareSide;
}

export interface FolderCompareSummary {
  same: number;
  different: number;
  leftOnly: number;
  rightOnly: number;
}

export interface FolderCompareResult {
  leftRoot: string;
  rightRoot: string;
  rows: FolderCompareRow[];
  summary: FolderCompareSummary;
  /** True when the scan hit the entry cap and the tree shown is partial. */
  truncated: boolean;
}

export interface LocalPlace {
  id: string;
  label: string;
  path: string;
  icon: string;
}

export interface LocalDrivePlace extends LocalPlace {
  totalBytes: number;
  freeBytes: number;
}

export interface LocalPlacesListing {
  home: LocalPlace | null;
  common: LocalPlace[];
  drives: LocalDrivePlace[];
}

export interface SftpTransferResult {
  name: string;
  files: number;
  folders: number;
  bytes: number;
}

export interface FileViewProbe {
  totalSize: number;
  mtimeMs: number;
  isText: boolean;
  magic: string | null;
}

export interface FileViewText {
  text: string;
  totalSize: number;
  bytesRead: number;
  truncated: boolean;
  fromEnd: boolean;
  mtimeMs: number;
  detectedEncoding: string;
}

export interface FileViewTextIndex {
  totalSize: number;
  totalLines: number;
  lineStride: number;
  checkpointOffsets: number[];
  mtimeMs: number;
  detectedEncoding: string;
}

export interface FileViewTextPage {
  text: string;
  startOffset: number;
  endOffset: number;
  totalSize: number;
  mtimeMs: number;
  detectedEncoding: string;
}

export interface FileViewTextSearchMatch {
  line: number;
  startColumn: number;
  endColumn: number;
  wrapped: boolean;
}

export interface FileViewBytes {
  base64: string;
  totalSize: number;
  offset: number;
  bytesRead: number;
  eof: boolean;
  mtimeMs: number;
}

export interface FileViewWriteResult {
  mtimeMs: number;
  size: number;
}

export interface PdfViewStatus {
  available: boolean;
  source: string | null;
  toolId: string;
}

export interface PdfRender {
  base64: string;
  page: number;
  pageCount: number;
}

export interface SftpTransferProgress {
  transferId: string;
  transferredBytes: number;
  totalBytes: number;
  progress: number;
}

export type LocalFileClipboardOperation = "copy" | "cut";

export interface LocalFileClipboard {
  operation: LocalFileClipboardOperation;
  paths: string[];
}

export interface SftpPathProperties {
  path: string;
  name: string;
  kind: "file" | "folder" | "symlink" | "other";
  size?: number;
  modified?: number;
  accessed?: number;
  permissions?: number;
  mode?: string;
  uid?: number;
  user?: string;
  gid?: number;
  group?: string;
}

export interface StartFtpSessionRequest {
  sessionId?: string;
  title: string;
  host: string;
  user: string;
  port?: number;
  secretOwnerId?: string;
  password?: string;
  path?: string;
  options: FtpConnectionOptions;
}

export interface FtpDirectoryEntry {
  name: string;
  kind: "file" | "folder" | "symlink" | "other";
  size?: number;
  modified?: number;
  permissions?: number;
  user?: string;
  group?: string;
}

export interface FtpDirectoryListing {
  sessionId: string;
  path: string;
  entries: FtpDirectoryEntry[];
}

export interface FtpSessionStarted extends FtpDirectoryListing {
  welcome?: string;
  features: string[];
}

export interface FtpTransferResult {
  name: string;
  files: number;
  folders: number;
  bytes: number;
}

export interface FtpTransferProgress {
  transferId: string;
  transferredBytes: number;
  totalBytes: number;
  progress: number;
}

export interface FtpPathProperties {
  path: string;
  name: string;
  kind: "file" | "folder" | "symlink" | "other";
  size?: number;
  modified?: number;
  permissions?: number;
  mode?: string;
  user?: string;
  group?: string;
}

export interface CloudStorageDirectoryEntry {
  name: string;
  kind: "file" | "folder";
  size?: number;
  modified?: number;
}

export interface CloudStorageDirectoryListing {
  sessionId: string;
  path: string;
  entries: CloudStorageDirectoryEntry[];
  /**
   * True when the provider returned a full listing page, so the folder may
   * hold more entries than are shown.
   */
  truncated: boolean;
}

export type CloudStorageSessionStarted = CloudStorageDirectoryListing;

export interface CloudStorageTransferResult {
  name: string;
  files: number;
  folders: number;
  bytes: number;
}

export interface CloudStorageTransferProgress {
  transferId: string;
  transferredBytes: number;
  totalBytes: number;
  progress: number;
}

export interface CloudStoragePathProperties {
  path: string;
  name: string;
  kind: "file" | "folder" | "symlink" | "other";
  size?: number;
  modified?: number;
  permissions?: number;
  mode?: string;
  user?: string;
  group?: string;
}

export interface SshTransportPlan {
  primaryLibrary: string;
  sftpCandidate: string;
  fallbackLibrary: string;
  systemSshRole: string;
}

export type SshConfigConnectionDraft = CreateConnectionRequest;

export interface UnsupportedSshDirective {
  line: number;
  hostPattern?: string;
  directive: string;
  value: string;
}

export interface SshConfigImportPreview {
  drafts: SshConfigConnectionDraft[];
  unsupportedDirectives: UnsupportedSshDirective[];
}

export type ImportFileFormat = "csv" | "tsv" | "rdcman" | "mobaxterm" | "putty" | "sshConfig" | "bookmarks";

export interface ImportedConnectionDraft {
  name: string;
  host: string;
  user: string;
  url?: string;
  port?: number;
  keyPath?: string;
  proxyJump?: string;
  type: "local" | "ssh" | "telnet" | "serial" | "url" | "rdp" | "vnc" | "ftp" | "localFiles";
  folderPath: string[];
}

export interface ImportFilePreview {
  format: ImportFileFormat;
  drafts: ImportedConnectionDraft[];
  warnings: string[];
}

export interface BookmarkTreeNode {
  id: string;
  name: string;
  type: "folder" | "bookmark";
  url?: string;
  children: BookmarkTreeNode[];
}

export interface BookmarkImportSource {
  id: string;
  label: string;
  browser: string;
  path: string;
  root: BookmarkTreeNode;
  warnings: string[];
}

export interface BrowserBookmarkSourcesResponse {
  sources: BookmarkImportSource[];
}

export interface ScanResultEntry {
  host: string;
  port: number;
  type: "ssh" | "telnet" | "rdp" | "vnc" | "url";
}

export interface ScanNetworkResponse {
  results: ScanResultEntry[];
  scannedHosts: number;
}

export interface ScanProgressEvent {
  scanId: string;
  completed: number;
  total: number;
}

export interface SshHostKeyPreview {
  host: string;
  port: number;
  algorithm: string;
  fingerprint: string;
  publicKey: string;
  status: "trusted" | "unknown" | "changed";
}

export interface GeneratedSshKeyPair {
  privateKeyPath: string;
  publicKeyPath: string;
}

export interface TransferSshPublicKeyResult {
  publicKeyPath: string;
}

export interface TrayRecentConnection {
  id: string;
  label: string;
}

export interface TrayMenuSnapshot {
  recentConnections: TrayRecentConnection[];
  dontSleepLabel: string;
  exitLabel: string;
  captureSectionLabel: string;
  captureRegionLabel: string;
  captureWindowLabel: string;
  captureFullscreenLabel: string;
}

export interface SystemFileMenuLabels {
  fileMenu: string;
  open: string;
}

export interface ShutdownTimerStatus {
  phase: "scheduled" | "warning";
  scheduledForUnixMs: number;
  shutdownAtUnixMs: number;
}

export interface CommandProposalPlan {
  prompt: string;
  command: string;
  reason: string;
  contextLabel: string;
  riskLabel: string;
  approvalRequired: boolean;
  extraConfirmationRequired: boolean;
  safetyNotes: string[];
}

export interface AgentChatMessage {
  role: "assistant" | "user";
  content: string;
  reasoningContent?: string;
  /**
   * Compact summaries of tool calls made in this assistant turn, replayed by
   * the backend as a short transcript so later turns remember prior tool work.
   */
  toolCalls?: Array<{ toolName: string; error?: string }>;
}

export interface AssistantSkillSummary {
  name: string;
  description: string;
  enabled: boolean;
  folderPath: string;
  invalidReason?: string | null;
}

export interface DownloadAndInstallAppUpdateRequest {
  assetKind: "windowsInstaller" | "windowsPortable";
  version: string;
  assetName: string;
  downloadUrl: string;
  checksumUrl: string;
}

  export interface AgentRunRequest {
    prompt: string;
    contextLabel: string;
    intent?: "chat" | "extensionCreation";
    selectedOutput?: string;
    pageContext?: {
      sourceLabel: string;
      text: string;
    };
    screenshot?: {
      sourceLabel: string;
      dataUrl: string;
  };
  screenshots?: Array<{
    sourceLabel: string;
    dataUrl: string;
  }>;
  files?: Array<{
    sourceLabel: string;
    fileData?: string;
    dataUrl?: string;
    mimeType?: string;
    text?: string;
  }>;
  systemContext?: string;
  /** Id of the active Connection, when one is. Scopes assistant memory. */
  activeConnectionId?: string;
  /** Assistant chat thread id; providers that route by conversation use it as their session id. */
  conversationId?: string;
  messages: AgentChatMessage[];
  outputLanguage?: string;
  allowTools?: boolean;
}

export interface AgentRunResponse {
  providerKind: string;
  model: string;
  content: string;
  reasoningContent?: string;
}

export interface AgentContextUsage {
  providerKind: string;
  model: string;
  contextLimitTokens: number;
  contextLimitApproximate: boolean;
  compactionTriggerChars: number;
  estimatedRequestChars: number;
  estimatedRequestTokens: number;
  estimatedUsagePercent: number;
  estimatedNonHistoryChars: number;
  estimatedHistoryChars: number;
  retainedMessages: number;
  omittedMessages: number;
}

export type AiStreamEvent =
  | { type: "reasoningDelta"; delta: string }
  | { type: "contentDelta"; delta: string }
  | { type: "toolCallStart"; toolId: string; toolName: string }
  | { type: "toolCallEnd"; toolId: string; toolName: string; error?: string }
  | { type: "skillInvocation"; skillName: string }
  | {
      type: "planUpdate";
      goal?: string;
      steps: Array<{
        id: string;
        label: string;
        status: "pending" | "running" | "completed" | "blocked";
        detail?: string;
      }>;
    }
  | { type: "contextUsage"; usage: AgentContextUsage }
  | { type: "done"; model: string; providerKind: string }
  | { type: "error"; message: string };

export interface DiagnosticsBundle {
  path: string;
  files: string[];
  warnings: string[];
}

export interface CaptureScreenshotRequest {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AssistantScreenshot {
  dataUrl: string;
  width: number;
  height: number;
}

export interface StoredScreenshot {
  id: string;
  path: string;
  fileName: string;
  thumbnailDataUrl: string;
  thumbnailPath: string | null;
  hasDraft: boolean;
  width: number;
  height: number;
  fileSizeBytes: number;
  capturedAt: number;
  createdAt: number;
  modifiedAt: number;
  takenAt: number | null;
  kind: "region" | "window" | "fullscreen" | "screenshot";
  mediaType: "image" | "video";
  format: string;
  durationMs: number | null;
}

export interface ScreenshotCaptureResult {
  storedScreenshot: StoredScreenshot | null;
  copiedToClipboard: boolean;
  openInEditor: boolean;
}

export interface FullScreenshot {
  id: string;
  fileName: string;
  dataUrl: string;
  width: number;
  height: number;
}

export interface EphemeralScreenshot extends FullScreenshot {
  path: string;
  fileSizeBytes: number;
}

export interface ListScreenshotsResponse {
  screenshots: StoredScreenshot[];
  total: number;
  hasMore: boolean;
}

export interface VideoDependencyStatus {
  available: boolean;
  source: "installer" | "path" | null;
  toolId: string;
}

export interface VideoRecordingSession {
  path: string;
  fileName: string;
  startedAt: number;
}

export interface VideoRecordingStatus {
  active: boolean;
  paused: boolean;
  fileName: string | null;
  startedAt: number | null;
  elapsedMs: number;
  mode: "window" | "fullscreen" | "region" | null;
  format: "mp4" | "webm" | "gif" | null;
  width: number | null;
  height: number | null;
}

export interface CompletedVideoRecording extends VideoRecordingSession {
  durationMs: number;
}

export const VIDEO_RECORDING_STARTED_EVENT = "kkterm://video-recording-started";
export const VIDEO_RECORDING_CANCELED_EVENT = "kkterm://video-recording-canceled";
export type CanceledVideoRecording = { path: string; error: string | null };
export const VIDEO_RECORDING_COMPLETED_EVENT = "kkterm://video-recording-completed";

export interface StartWebviewSessionRequest {
  sessionId: string;
  url: string;
  dataPartition?: string;
  userAgent?: string;
  downloadFolder?: string;
  downloadFolderTitle?: string;
  proxyUrl?: string;
  ignoreCertificateErrors?: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WebviewSessionStarted {
  sessionId: string;
  label: string;
  partition: string;
  externalLinkToken: string;
  downloadFolder: string;
}

export interface UpdateWebviewBoundsRequest {
  sessionId: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface SetWebviewVisibilityRequest {
  sessionId: string;
  visible: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WebviewNavigateRequest {
  sessionId: string;
  url: string;
}

export interface WebviewSimpleRequest {
  sessionId: string;
}

export interface WebviewCaptureCredentialRequest extends WebviewSimpleRequest {
  nonce: string;
}

export interface WebviewPageCaptureStateRequest extends WebviewSimpleRequest {
  nonce: string;
  x?: number;
  y?: number;
}

export interface FillWebviewCredentialRequest {
  sessionId: string;
  connectionId: string;
  pageUrl?: string;
  automatic?: boolean;
}

export interface StartRdpSessionRequest {
  sessionId: string;
  connectionName: string;
  host: string;
  user: string;
  url?: string;
  port?: number;
  secretOwnerId?: string;
  password?: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor?: number;
  options?: RdpSettings;
}

export interface RdpSessionStarted {
  sessionId: string;
  host: string;
  port: number;
  control: string;
}

export interface RdpSessionStatus {
  sessionId: string;
  connectionState: number;
  connected: boolean;
}

export interface RdpStartupFullscreenState {
  appForeground: boolean;
  activationGeneration: number;
}

export interface UpdateRdpBoundsRequest {
  sessionId: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor?: number;
  /**
   * Re-apply the remote desktop resize even when the cached size already
   * matches. Used by the post-connect settle passes; defaults to false.
   */
  force?: boolean;
  /**
   * Only re-assert the full-screen display. The native side ignores the request
   * unless the Session is full screen, so it never resizes the windowed Pane.
   */
  fullscreenOnly?: boolean;
}

export interface SetRdpVisibilityRequest {
  sessionId: string;
  visible: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor?: number;
}

export interface SyncRdpDisplaySizeRequest {
  sessionId: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor?: number;
}

export interface RdpDisplaySizeSync {
  sessionId: string;
  connectionState: number;
  connected: boolean;
  displaySynced: boolean;
  desktopWidth: number;
  desktopHeight: number;
}

export interface RdpSimpleRequest {
  sessionId: string;
}

export interface EnterRdpFullscreenRequest extends RdpSimpleRequest {
  connectionName: string;
  /** Startup requests stay valid only during their original app activation. */
  activationGeneration?: number;
}

export type RdpTextMode = "clipboard" | "sendKeys";

export interface SendRdpTextRequest {
  sessionId: string;
  text: string;
  mode?: RdpTextMode;
  pressEnter?: boolean;
}

export interface SendRdpKeyPressRequest {
  sessionId: string;
  key: string;
}

export interface SendRdpMouseClickRequest {
  sessionId: string;
  x: number;
  y: number;
  button: "left" | "right" | "middle";
}

export interface RdpTextSent {
  sessionId: string;
  mode: RdpTextMode;
  fellBack: boolean;
  charCount: number;
}

export interface StartVncSessionRequest {
  sessionId: string;
  host: string;
  port?: number;
  username?: string;
  secretOwnerId?: string;
  password?: string;
  options?: VncSettings;
}

export interface VncSessionStarted {
  sessionId: string;
  host: string;
  port: number;
}

export interface VncSessionStatus {
  sessionId: string;
  connected: boolean;
}

export interface VncPointerEventRequest {
  sessionId: string;
  x: number;
  y: number;
  buttonMask: number;
  coalescible?: boolean;
}

export interface VncKeyEventRequest {
  sessionId: string;
  key: number;
  down: boolean;
}

export interface VncSimpleRequest {
  sessionId: string;
}

export interface VncFrameRequest {
  sessionId: string;
  frameId: number;
}

export interface StartRdpClientSessionRequest {
  sessionId: string;
  host: string;
  port?: number;
  username: string;
  domain?: string;
  secretOwnerId?: string;
  password?: string;
  desktopWidth?: number;
  desktopHeight?: number;
  administrativeSession?: boolean;
  sharedLocalFolders?: string[];
  /** Legacy single-folder payload accepted by older backends. */
  sharedLocalFolder?: string;
}

export interface RdpClientSessionStarted {
  sessionId: string;
  host: string;
  port: number;
}

export interface RdpClientSessionStatus {
  sessionId: string;
  connected: boolean;
}

export interface RdpClientPointerEventRequest {
  sessionId: string;
  x: number;
  y: number;
  buttonMask: number;
}

export interface RdpClientKeyEventRequest {
  sessionId: string;
  scancode: number;
  down: boolean;
}

export interface RdpClientTextRequest {
  sessionId: string;
  text: string;
}

export interface RdpClientSimpleRequest {
  sessionId: string;
}

export interface GitHubCopilotDeviceFlow {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
}

/** The single rich-text note bound to a Connection. Present only once the
 *  user has saved; its absence is what makes a Connection "noteless". */
export type ConnectionNote = {
  connectionId: string;
  contentHtml: string;
  createdAt: string;
  updatedAt: string;
};

/** One image embedded in a Connection note, stored out of line from the HTML. */
export type NoteAsset = {
  id: string;
  mimeType: string;
  bytes: number[];
};

export type GitHubCopilotDevicePollStatus = "pending" | "slowDown" | "authorized";

export interface GitHubCopilotDevicePollResponse {
  status: GitHubCopilotDevicePollStatus;
  interval?: number | null;
}

export interface GitHubCopilotModelOption {
  id: string;
  label: string;
  supportsImageInput?: boolean | null;
}

export interface AiProviderModelOption {
  id: string;
  label: string;
  supportsImageInput?: boolean | null;
}

export type AiCliBackendKind = "codex" | "claudeCode" | "cursor";

export interface GitHubCopilotCliStatus {
  installed: boolean;
  command?: string | null;
  version?: string | null;
  error?: string | null;
}

export interface AiCliBackendStatus {
  provider: AiCliBackendKind;
  command: string;
  installed: boolean;
  authenticated: boolean;
  version?: string | null;
  error?: string | null;
}

export interface AssistantChatThreadRecord {
  id: string;
  title: string;
  contextLabel: string;
  messagesJson: string;
  createdAt: string;
  updatedAt: string;
}

export interface AssistantChatThreadSummaryRecord {
  id: string;
  title: string;
  contextLabel: string;
  preview: string;
  createdAt: string;
  updatedAt: string;
}

export interface CurrencyRatesResult {
  base: string;
  date: string;
  rates: Record<string, number>;
  source: string;
}

export type NetError = {
  kind:
    | "timeout" | "refused" | "unreachable" | "hostNotFound" | "permissionDenied"
    | "invalidArgument" | "resolverError" | "cancelled" | "concurrencyLimit"
    | "policyDisabled" | "internal";
  hint?: string;
  reason?: string;
};

type CommandMap = {
  system_cleaner_list_drives: {
    args: undefined;
    result: import("../modules/system-cleaner/types").SystemCleanerDrive[];
  };
  system_cleaner_catalog: {
    args: undefined;
    result: import("../modules/system-cleaner/types").SystemCleanerRecipeCatalogEntry[];
  };
  system_cleaner_list_apps: {
    args: undefined;
    result: import("../modules/system-cleaner/types").SystemCleanerInstalledApp[];
  };
  system_cleaner_scan: {
    args: { root?: string };
    result: import("../modules/system-cleaner/types").SystemCleanerOverview;
  };
  system_cleaner_list_directory: {
    args: { path: string };
    result: import("../modules/system-cleaner/types").SystemCleanerDirectoryListing;
  };
  system_cleaner_clean: {
    args: { ids: string[] };
    result: number;
  };
  system_cleaner_build_cleanup_plan: {
    args: { ids: string[] };
    result: import("../modules/system-cleaner/types").SystemCleanerCleanupPlan;
  };
  system_cleaner_execute_cleanup_plan: {
    args: { token: string; retryPaths?: string[] };
    result: import("../modules/system-cleaner/types").SystemCleanerCleanupResult;
  };
  system_cleaner_cancel_cleanup: {
    args: undefined;
    result: void;
  };
  system_cleaner_history: {
    args: { limit?: number };
    result: import("../modules/system-cleaner/types").SystemCleanerHistoryRecord[];
  };
  system_cleaner_list_appx_packages: {
    args: undefined;
    result: import("../modules/system-cleaner/types").SystemCleanerAppxPackage[];
  };
  system_cleaner_remove_appx_package: {
    args: { packageFullName: string };
    result: void;
  };
  system_cleaner_windows_maintenance_status: {
    args: undefined;
    result: import("../modules/system-cleaner/types").SystemCleanerWindowsMaintenanceStatus;
  };
  system_cleaner_empty_recycle_bin: {
    args: undefined;
    result: number;
  };
  system_cleaner_clear_delivery_optimization: {
    args: undefined;
    result: void;
  };
  system_cleaner_start_component_cleanup: {
    args: undefined;
    result: void;
  };
  system_cleaner_delete_review_files: {
    args: { paths: string[] };
    result: number;
  };
  system_cleaner_uninstall: {
    args: { appId: string };
    result: void;
  };
  app_bootstrap: {
    args: undefined;
    result: AppBootstrap;
  };
  take_launch_paths: {
    args: undefined;
    result: LaunchPath[];
  };
  is_debug_build: {
    args: undefined;
    result: boolean;
  };
  get_app_update_target_triple: {
    args: undefined;
    result: "windows-x64" | "windows-arm64";
  };
  download_app_update: {
    args: { jobId: string; request: DownloadAndInstallAppUpdateRequest };
    result: void;
  };
  cancel_app_update_download: {
    args: { jobId: string };
    result: void;
  };
  take_portable_update_error: {
    args: undefined;
    result: string | null;
  };
  install_downloaded_app_update: {
    args: { request: DownloadAndInstallAppUpdateRequest };
    result: void;
  };
  fetch_currency_rates: {
    args: undefined;
    result: CurrencyRatesResult;
  };
  debug_frontend_heartbeat: {
    args: {
      heartbeat: {
        documentHasFocus: boolean;
        visibilityState: string;
        rafAgeMs: number | null;
        pointerAgeMs: number | null;
        keyAgeMs: number | null;
        windowFocusAgeMs: number | null;
        windowBlurAgeMs: number | null;
      };
    };
    result: void;
  };
  ui_debug_log: {
    args: { event: string; payload: Record<string, unknown> };
    result: void;
  };
  url_connection_debug_log: {
    args: { event: string; payload: Record<string, unknown> };
    result: void;
  };
  focus_main_window: {
    args: undefined;
    result: void;
  };
  minimize_main_window: {
    args: undefined;
    result: void;
  };
  restore_main_window: {
    args: undefined;
    result: void;
  };
  list_display_monitors: {
    args: undefined;
    result: DisplayMonitor[];
  };
  open_remote_fullscreen_window: {
    args: { request: OpenRemoteFullscreenParams };
    result: void;
  };
  close_remote_fullscreen_window: {
    args: { sessionId: string };
    result: void;
  };
  show_native_tooltip: {
    args: {
      request: {
        label: string;
        x: number;
        y: number;
      };
    };
    result: boolean;
  };
  hide_native_tooltip: {
    args: undefined;
    result: void;
  };
  list_connection_tree: {
    args: { workspaceId?: string } | undefined;
    result: ConnectionTree;
  };
  itops_list_sites: {
    args: undefined;
    result: Site[];
  };
  itops_create_site: {
    args: {
      name: string;
      memberIds: string[];
      filter: SiteFilter | null;
      transport: ItopsTransport;
      iconColor: string | null;
      iconDataUrl: string | null;
      iconBackgroundColor: string | null;
    };
    result: Site;
  };
  itops_update_site: {
    args: {
      id: string;
      name: string;
      memberIds: string[];
      filter: SiteFilter | null;
      transport: ItopsTransport;
      iconColor: string | null;
      iconDataUrl: string | null;
      iconBackgroundColor: string | null;
    };
    result: Site;
  };
  itops_remove_site: {
    args: { id: string };
    result: void;
  };
  itops_reorder_sites: {
    args: { orderedIds: string[] };
    result: void;
  };
  itops_resolve_site: {
    args: { id: string };
    result: ResolvedHost[];
  };
  // Site topology: Racks + Rack Devices (docs/SITE.md Phase B).
  itops_list_racks: {
    args: { siteId: string };
    result: Rack[];
  };
  itops_list_server_rooms: {
    args: { siteId: string };
    result: ServerRoom[];
  };
  itops_create_server_room: {
    args: { siteId: string; name: string; floorColor: string };
    result: ServerRoom;
  };
  itops_update_server_room: {
    args: { id: string; name: string; floorColor: string };
    result: ServerRoom;
  };
  itops_delete_server_room: {
    args: { id: string };
    result: void;
  };
  itops_duplicate_server_room: {
    args: { id: string; name: string; floorColor: string };
    result: ServerRoom;
  };
  itops_create_rack: {
    args: {
      siteId: string;
      name: string;
      serverRoom: string;
      rackGroup: string;
      shell?: string | null;
      heightU: number;
      depthMm: number;
      powerCapacityW?: number | null;
    };
    result: Rack;
  };
  itops_update_rack: {
    args: {
      id: string;
      name: string;
      serverRoom: string;
      rackGroup: string;
      shell?: string | null;
      heightU: number;
      depthMm: number;
      powerCapacityW?: number | null;
    };
    result: Rack;
  };
  itops_duplicate_rack: {
    args: {
      id: string;
      name: string;
      serverRoom: string;
      rackGroup: string;
      shell?: string | null;
      heightU: number;
      depthMm: number;
      powerCapacityW?: number | null;
      gridX?: number | null;
      gridY?: number | null;
      facing?: number | null;
    };
    result: Rack;
  };
  itops_set_rack_placements: {
    args: { kind: "floor" | "grid"; entries: { id: string; x: number; y: number }[] };
    result: void;
  };
  itops_set_rack_facings: {
    args: { entries: { id: string; facing: number }[] };
    result: void;
  };
  itops_list_room_objects: {
    args: { siteId: string; serverRoom: string };
    result: { id: string; kind: string; x: number; y: number; z: number; rot: number }[];
  };
  itops_set_room_objects: {
    args: {
      siteId: string;
      serverRoom: string;
      objects: { id: string; kind: string; x: number; y: number; z: number; rot: number }[];
    };
    result: void;
  };
  itops_set_site_background: {
    args: { siteId: string; background: DashboardBackground | null };
    result: Site;
  };
  itops_set_server_room_background: {
    args: { siteId: string; serverRoom: string; background: DashboardBackground | null };
    result: Site;
  };
  itops_set_room_icon: {
    args: { siteId: string; serverRoom: string; icon: RoomIconEntry | null };
    result: Site;
  };
  itops_set_rack_background: {
    args: { id: string; background: DashboardBackground | null };
    result: Rack;
  };
  itops_delete_rack: {
    args: { id: string };
    result: void;
  };
  itops_reorder_racks: {
    args: { siteId: string; orderedIds: string[] };
    result: void;
  };
  itops_place_rack_item: {
    args: {
      rackId: string;
      connectionId: string | null;
      kind: RackItemKind;
      label: string;
      startU: number;
      heightU: number;
      mountFace?: "front" | "rear";
      metadata?: RackItemMetadata;
    };
    result: RackItem;
  };
  itops_update_rack_item: {
    args: {
      id: string;
      kind: RackItemKind;
      connectionId: string | null;
      label: string;
      metadata?: RackItemMetadata;
      startU?: number;
      heightU?: number;
      mountFace?: "front" | "rear";
    };
    result: RackItem;
  };
  itops_move_rack_item: {
    args: { id: string; rackId: string; startU: number; heightU: number; slot?: number; mountFace?: "front" | "rear" };
    result: RackItem;
  };
  itops_remove_rack_item: {
    args: { id: string };
    result: void;
  };
  itops_refresh_rack_item_snmp: {
    args: { id: string };
    result: RackItem;
  };
  // IT Ops Hosts (docs/ITOPS.md Hosts).
  itops_list_hosts: {
    args: { siteId: string };
    result: SiteHost[];
  };
  itops_create_host: {
    args: {
      siteId: string;
      hostname: string;
      label: string;
      kind: HostKind;
      parentHostId: string | null;
      notes: string;
    };
    result: SiteHost;
  };
  itops_update_host: {
    args: {
      id: string;
      hostname: string;
      label: string;
      kind: HostKind;
      parentHostId: string | null;
      connectionIds: string[];
      notes: string;
    };
    result: SiteHost;
  };
  itops_delete_host: {
    args: { id: string };
    result: void;
  };
  itops_import_hosts: {
    args: { siteId: string; hostnames: string[] };
    result: HostImportResult;
  };
  itops_import_hosts_from_connections: {
    args: { siteId: string; connectionIds: string[] };
    result: HostImportResult;
  };
  itops_set_host_execution: {
    args: { id: string; execution: HostExecutionConfig };
    result: SiteHost;
  };
  itops_scan_hosts: {
    args: { siteId: string; hostIds: string[] };
    result: SiteHost[];
  };
  itops_get_connection: {
    args: { id: string };
    result: Connection;
  };
  itops_start_batch_run: {
    args: { siteId: string; task: BatchTask; scope?: RunScope | null; taskId?: string | null };
    result: string;
  };
  itops_cancel_batch_run: {
    args: { runId: string };
    result: void;
  };
  itops_list_run_history: {
    args: { limit?: number } | undefined;
    result: RunHistoryEntry[];
  };
  itops_list_tasks: {
    args: undefined;
    result: ItopsTask[];
  };
  itops_create_task: {
    args: { name: string; description: string; applicableOs: import("../types").TaskOperatingSystem[]; task: BatchTask };
    result: ItopsTask;
  };
  itops_update_task: {
    args: { id: string; name: string; description: string; applicableOs: import("../types").TaskOperatingSystem[]; task: BatchTask };
    result: ItopsTask;
  };
  itops_remove_task: {
    args: { id: string };
    result: void;
  };
  itops_list_vlans: {
    args: undefined;
    result: import("../types").Vlan[];
  };
  itops_custom_field_snapshot: {
    args: undefined;
    result: import("../modules/itops/customFieldTypes").CustomFieldSnapshot;
  };
  itops_set_custom_fields: {
    args: { fields: import("../modules/itops/customFieldTypes").CustomFieldDefinition[] };
    result: import("../modules/itops/customFieldTypes").CustomFieldSnapshot;
  };
  itops_create_vlan: {
    args: {
      vid: number;
      name: string;
      description: string;
      siteId: string | null;
      accent: number;
      customFields?: import("../modules/itops/customFieldTypes").CustomFieldValues;
    };
    result: import("../types").Vlan;
  };
  itops_update_vlan: {
    args: {
      id: string;
      vid: number;
      name: string;
      description: string;
      siteId: string | null;
      accent: number;
      customFields?: import("../modules/itops/customFieldTypes").CustomFieldValues;
    };
    result: import("../types").Vlan;
  };
  itops_remove_vlan: {
    args: { id: string };
    result: void;
  };
  itops_ipam_snapshot: {
    args: undefined;
    result: import("../types").IpamSnapshot;
  };
  itops_import_ipam: {
    args: { batch: import("../types").IpamImportBatch };
    result: import("../types").IpamImportResult;
  };
  itops_resolve_ipam_import_hostnames: {
    args: { addresses: import("../types").IpamImportAddressInput[] };
    result: import("../types").IpamImportAddressInput[];
  };
  itops_read_ipam_xlsx: {
    args: { path: string };
    result: import("../types").IpamWorkbookSheet;
  };
  itops_create_ip_prefix: {
    args: {
      cidr: string;
      vrf: string;
      role: string;
      status: import("../types").PrefixStatus;
      description: string;
      siteId: string | null;
      vlanId: string | null;
      customFields?: import("../modules/itops/customFieldTypes").CustomFieldValues;
    };
    result: import("../types").IpPrefix;
  };
  itops_update_ip_prefix: {
    args: {
      id: string;
      cidr: string;
      vrf: string;
      role: string;
      status: import("../types").PrefixStatus;
      description: string;
      siteId: string | null;
      vlanId: string | null;
      customFields?: import("../modules/itops/customFieldTypes").CustomFieldValues;
    };
    result: import("../types").IpPrefix;
  };
  itops_remove_ip_prefix: {
    args: { id: string };
    result: void;
  };
  itops_create_ip_address: {
    args: {
      address: string;
      vrf: string;
      status: import("../types").AddressStatus;
      dnsName: string;
      deviceType: import("../types").IpamDeviceType | null;
      deviceModel: string;
      description: string;
      siteId: string | null;
      hostId: string | null;
      connectionId: string | null;
      rackItemId: string | null;
      customFields?: import("../modules/itops/customFieldTypes").CustomFieldValues;
    };
    result: import("../types").IpAddressRecord;
  };
  itops_update_ip_address: {
    args: {
      id: string;
      address: string;
      vrf: string;
      status: import("../types").AddressStatus;
      dnsName: string;
      deviceType: import("../types").IpamDeviceType | null;
      deviceModel: string;
      description: string;
      siteId: string | null;
      hostId: string | null;
      connectionId: string | null;
      rackItemId: string | null;
      customFields?: import("../modules/itops/customFieldTypes").CustomFieldValues;
    };
    result: import("../types").IpAddressRecord;
  };
  itops_remove_ip_address: {
    args: { id: string };
    result: void;
  };
  itops_suggest_free_addresses: {
    args: { cidr: string; vrf: string; limit?: number };
    result: string[];
  };
  itops_scan_ip_prefixes: {
    args: { prefixIds: string[] };
    result: import("../types").IpamScanResult[];
  };
  itops_list_network_maps: {
    args: undefined;
    result: import("../types").NetworkMap[];
  };
  itops_create_network_map: {
    args: {
      name: string;
      description: string;
      siteId: string | null;
      graph?: import("../types").NetworkGraph | null;
    };
    result: import("../types").NetworkMap;
  };
  itops_update_network_map: {
    args: {
      id: string;
      name: string;
      description: string;
      siteId: string | null;
      graph: import("../types").NetworkGraph;
    };
    result: import("../types").NetworkMap;
  };
  itops_remove_network_map: {
    args: { id: string };
    result: void;
  };
  list_workspaces: {
    args: undefined;
    result: Workspace[];
  };
  create_workspace: {
    args: { request: CreateWorkspaceRequest };
    result: Workspace;
  };
  rename_workspace: {
    args: { request: RenameWorkspaceRequest };
    result: Workspace;
  };
  delete_workspace: {
    args: { id: string };
    result: null;
  };
  reorder_workspaces: {
    args: { request: ReorderWorkspacesRequest };
    result: Workspace[];
  };
  create_connection: {
    args: { request: CreateConnectionRequest };
    result: Connection;
  };
  create_connection_folder: {
    args: { request: CreateConnectionFolderRequest };
    result: ConnectionFolder;
  };
  rename_connection_folder: {
    args: { request: RenameConnectionFolderRequest };
    result: ConnectionFolder;
  };
  update_connection_folder_icon_data_url: {
    args: { folderId: string; iconDataUrl?: string | null };
    result: ConnectionFolder;
  };
  delete_connection_folder: {
    args: { folderId: string };
    result: null;
  };
  rename_connection: {
    args: { request: RenameConnectionRequest };
    result: Connection;
  };
  update_connection: {
    args: { request: UpdateConnectionRequest };
    result: Connection;
  };
  update_connection_icon_data_url: {
    args: { connectionId: string; iconDataUrl?: string | null };
    result: Connection | null;
  };
  update_connection_icon_color: {
    args: { connectionId: string; iconColor?: string | null };
    result: Connection | null;
  };
  update_connection_icon_background_color: {
    args: { connectionId: string; iconBackgroundColor?: string | null };
    result: Connection | null;
  };
  update_connection_tab_title: {
    args: { connectionId: string; tabTitle?: string | null };
    result: Connection | null;
  };
  update_connection_terminal_appearance: {
    args: { connectionId: string; terminalOpacity?: number | null; terminalBackground?: DashboardBackground | null };
    result: Connection | null;
  };
  update_connection_terminal_color_scheme: {
    args: { connectionId: string; terminalColorScheme?: string | null };
    result: Connection | null;
  };
  update_connection_terminal_syntax_highlight_profile: {
    args: { connectionId: string; profileId?: string | null };
    result: Connection | null;
  };
  update_connection_file_browser_view_options: {
    args: { connectionId: string; viewOptions?: FileBrowserViewOptions | null };
    result: Connection | null;
  };
  update_connection_ssh_port_forwardings: {
    args: { connectionId: string; forwardings?: Connection["sshPortForwardings"] };
    result: Connection | null;
  };
  delete_connection: {
    args: { connectionId: string };
    result: null;
  };
  duplicate_connection: {
    args: { request: DuplicateConnectionRequest };
    result: Connection;
  };
  move_connection_folder: {
    args: { request: MoveConnectionFolderRequest };
    result: ConnectionTree;
  };
  move_connection: {
    args: { request: MoveConnectionRequest };
    result: ConnectionTree;
  };
  update_url_connection_icon_from_page: {
    args: { connectionId: string; pageUrl: string };
    result: Connection | null;
  };
  upsert_url_credential: {
    args: {
      request: {
        connectionId: string;
        username: string;
        pageUrl?: string;
        usernameSelector?: string;
        passwordSelector?: string;
        fieldValues?: string;
      };
    };
    result: Connection;
  };
  list_url_credentials: {
    args: undefined;
    result: UrlCredentialSummary[];
  };
  delete_url_credential: {
    args: { connectionId: string };
    result: null;
  };
  list_url_data_partitions: {
    args: undefined;
    result: UrlDataPartitionSummary[];
  };
  list_serial_ports: {
    args: undefined;
    result: string[];
  };
  clear_url_data_partition: {
    args: { name: string };
    result: null;
  };
  get_general_settings: {
    args: undefined;
    result: GeneralSettings;
  };
  app_store_file_access: {
    args: { request: { action: "select" | "authorize" | "drop"; path?: string; directory?: boolean; title: string } };
    result: string[];
  };
  get_app_mode: {
    args: undefined;
    result: AppModeInfo;
  };
  get_store_trial_expired: {
    args: undefined;
    result: boolean | null;
  };
  create_portable_copy: {
    args: { request: { destination: string; segments: string[] } };
    result: CreatedPortableCopy;
  };
  launch_portable_copy: {
    args: { destination: string };
    result: void;
  };
  update_general_settings: {
    args: { request: GeneralSettings };
    result: GeneralSettings;
  };
  get_credential_settings: {
    args: undefined;
    result: CredentialSettings;
  };
  update_credential_settings: {
    args: { request: CredentialSettings };
    result: CredentialSettings;
  };
  configure_encrypted_file_secret_store: {
    args: { request: ConfigureEncryptedFileSecretStoreRequest };
    result: ConfigureEncryptedFileSecretStoreResult;
  };
  change_encrypted_file_secret_store_password: {
    args: { request: ChangeEncryptedFileSecretStorePasswordRequest };
    result: KeychainStatus;
  };
  credential_secret_store_status: {
    args: undefined;
    result: CredentialSecretStoreStatus;
  };
  lock_encrypted_file_secret_store: {
    args: undefined;
    result: CredentialSecretStoreStatus;
  };
  get_app_launcher_settings: {
    args: undefined;
    result: AppLauncherSettings;
  };
  update_app_launcher_settings: {
    args: { request: AppLauncherSettings };
    result: AppLauncherSettings;
  };
  get_dashboard_settings: {
    args: undefined;
    result: DashboardSettings;
  };
  update_dashboard_settings: {
    args: { request: DashboardSettings };
    result: DashboardSettings;
  };
  dashboard_report_widget_health: {
    args: { instanceId: string; state: string; error: string | null };
    result: void;
  };
  prepare_app_launcher_entry: {
    args: { request: { path: string } };
    result: PreparedAppLauncherEntry;
  };
  launch_app_launcher_entry: {
    args: {
      request: {
        path: string;
        arguments?: string | null;
        workingDirectory?: string | null;
        mode: AppLauncherLaunchMode;
      };
    };
    result: null;
  };
  import_settings_database: {
    args: { path: string };
    result: ImportedDatabaseSnapshot;
  };
  export_settings_database: {
    args: { path: string };
    result: DatabaseBackupInfo;
  };
  export_selective_database: {
    args: {
      path: string;
      segments: string[];
      includeCredentials: boolean;
      passphrase: string | null;
    };
    result: SelectiveExportInfo;
  };
  inspect_selective_database: {
    args: { path: string };
    result: SelectiveManifest;
  };
  import_selective_database: {
    args: {
      path: string;
      actions: Record<string, string>;
      passphrase: string | null;
      encryptedStorePassword: string | null;
    };
    result: SelectiveImportResult;
  };
  read_dashboard_widget_import_file: {
    args: { path: string };
    result: string;
  };
  get_database_folder: {
    args: undefined;
    result: string;
  };
  appearance_data: {
    args: { request: Record<string, unknown> };
    result: unknown;
  };
  get_terminal_settings: {
    args: undefined;
    result: TerminalSettings;
  };
  update_terminal_settings: {
    args: { request: TerminalSettings };
    result: TerminalSettings;
  };
  get_appearance_settings: {
    args: undefined;
    result: AppearanceSettings;
  };
  update_appearance_settings: {
    args: { request: AppearanceSettings };
    result: AppearanceSettings;
  };
  get_system_accent_color: {
    args: undefined;
    result: SystemAccentColor | null;
  };
  get_custom_fonts_folder: {
    args: undefined;
    result: string;
  };
  open_custom_fonts_folder: {
    args: undefined;
    result: void;
  };
  open_log_folder: {
    args: undefined;
    result: void;
  };
  list_custom_fonts: {
    args: undefined;
    result: CustomFont[];
  };
  list_system_fonts: {
    args: undefined;
    result: SystemFont[];
  };
  load_custom_font_data: {
    args: { path: string };
    result: { dataBase64: string };
  };
  get_ssh_settings: {
    args: undefined;
    result: SshSettings;
  };
  update_ssh_settings: {
    args: { request: SshSettings };
    result: SshSettings;
  };
  launch_ssh_x_server: {
    args: undefined;
    result: {
      started: boolean;
      alreadyRunning: boolean;
      executablePath?: string;
      display: number;
    };
  };
  generate_ssh_key_pair: {
    args: { request: { email: string; passphrase?: string } };
    result: GeneratedSshKeyPair;
  };
  transfer_ssh_public_key: {
    args: {
      request: {
        sessionId: string;
        host: string;
        port?: number;
        username: string;
        password: string;
        keyPath?: string;
        proxyJump?: string;
        sshSocksProxy?: string;
        sshSocksProxyUsername?: string;
        sshSocksProxySecretOwnerId?: string;
        sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
      };
    };
    result: TransferSshPublicKeyResult;
  };
  get_sftp_settings: {
    args: undefined;
    result: SftpSettings;
  };
  update_sftp_settings: {
    args: { request: SftpSettings };
    result: SftpSettings;
  };
  get_url_settings: {
    args: undefined;
    result: UrlSettings;
  };
  update_url_settings: {
    args: { request: UrlSettings };
    result: UrlSettings;
  };
  get_rdp_settings: {
    args: undefined;
    result: RdpSettings;
  };
  update_rdp_settings: {
    args: { request: RdpSettings };
    result: RdpSettings;
  };
  get_vnc_settings: {
    args: undefined;
    result: VncSettings;
  };
  update_vnc_settings: {
    args: { request: VncSettings };
    result: VncSettings;
  };
  get_ai_provider_settings: {
    args: undefined;
    result: AiProviderSettings;
  };
  update_ai_provider_settings: {
    args: { request: AiProviderSettings };
    result: AiProviderSettings;
  };
  list_assistant_skills: {
    args: undefined;
    result: AssistantSkillSummary[];
  };
  set_custom_assistant_skills_enabled: {
    args: { enabled: boolean };
    result: AiProviderSettings;
  };
  set_assistant_skill_enabled: {
    args: { name: string; enabled: boolean };
    result: AiProviderSettings;
  };
  open_assistant_skills_folder: {
    args: undefined;
    result: null;
  };
  open_assistant_skill: {
    args: { name: string };
    result: null;
  };
  open_custom_assistant_skills_folder: {
    args: undefined;
    result: null;
  };
  get_built_in_mcp_command_path: {
    args: undefined;
    result: string;
  };
  open_built_in_mcp_config_location: {
    args: {
      location: "codex" | "claudeCode" | "antigravity" | "githubCopilot" | "openCode";
    };
    result: null;
  };
  list_assistant_chat_threads: {
    args: undefined;
    result: AssistantChatThreadRecord[];
  };
  list_assistant_chat_thread_summaries: {
    args: undefined;
    result: AssistantChatThreadSummaryRecord[];
  };
  get_assistant_chat_thread: {
    args: { threadId: string };
    result: AssistantChatThreadRecord;
  };
  upsert_assistant_chat_thread: {
    args: { request: AssistantChatThreadRecord };
    result: AssistantChatThreadRecord;
  };
  delete_assistant_chat_thread: {
    args: { threadId: string };
    result: null;
  };
  list_durable_ui_state: {
    args: { prefix: string };
    result: { key: string; value: string }[];
  };
  get_durable_ui_state: {
    args: { key: string };
    result: string | null;
  };
  set_durable_ui_state: {
    args: { key: string; value: string };
    result: null;
  };
  delete_durable_ui_state: {
    args: { key: string };
    result: null;
  };
  delete_durable_ui_state_by_prefix: {
    args: { prefix: string };
    result: null;
  };
  get_connection_note: {
    args: { connectionId: string };
    result: ConnectionNote | null;
  };
  list_connection_note_ids: {
    args: undefined;
    result: string[];
  };
  save_connection_note: {
    args: { connectionId: string; contentHtml: string };
    result: ConnectionNote;
  };
  delete_connection_note: {
    args: { connectionId: string };
    result: null;
  };
  put_note_asset: {
    args: { connectionId: string; mimeType: string; bytes: number[] };
    result: string;
  };
  get_note_asset: {
    args: { assetId: string };
    result: NoteAsset | null;
  };
  prune_note_assets: {
    args: { connectionId: string; referencedIds: string[] };
    result: number;
  };
  start_github_copilot_device_flow: {
    args: undefined;
    result: GitHubCopilotDeviceFlow;
  };
  poll_github_copilot_device_flow: {
    args: { request: { deviceCode: string } };
    result: GitHubCopilotDevicePollResponse;
  };
  list_github_copilot_models: {
    args: undefined;
    result: GitHubCopilotModelOption[];
  };
  get_github_copilot_cli_status: {
    args: undefined;
    result: GitHubCopilotCliStatus;
  };
  list_ai_provider_models: {
    args: {
      request: {
        providerKind: string;
        baseUrl: string;
        extraHeaders?: string;
        allowInsecureTls?: boolean;
      };
    };
    result: AiProviderModelOption[];
  };
  get_ai_cli_backend_status: {
    args: { provider: AiCliBackendKind };
    result: AiCliBackendStatus;
  };
  open_ai_cli_backend_auth: {
    args: { provider: AiCliBackendKind };
    result: null;
  };
  plan_command_proposal: {
    args: {
      request: {
        prompt: string;
        command: string;
        reason: string;
        contextLabel: string;
        selectedOutput?: string;
      };
    };
    result: CommandProposalPlan;
  };
  complete_assistant_live_tool_request: {
    args: { completion: { requestId: string; result: string } };
    result: null;
  };
  complete_assistant_tool_approval_request: {
    args: { completion: { requestId: string; approved: boolean } };
    result: null;
  };
  run_ai_agent: {
    args: { request: AgentRunRequest };
    result: AgentRunResponse;
  };
  run_ai_agent_streaming: {
    args: { channel: Channel<AiStreamEvent>; request: AgentRunRequest };
    result: AgentRunResponse;
  };
  cancel_assistant_streams: {
    args: undefined;
    result: null;
  };
  ai_coding_usage_load: {
    args: undefined;
    result: AiCodingUsageState;
  };
  ai_coding_usage_connect: {
    args: { provider: AiCodingUsageProvider };
    result: AiCodingUsageProviderState;
  };
  ai_coding_usage_refresh: {
    args: { provider?: AiCodingUsageProvider | null };
    result: AiCodingUsageState;
  };
  ai_coding_usage_reconnect: {
    args: { provider: AiCodingUsageProvider };
    result: AiCodingUsageProviderState;
  };
  ai_coding_usage_disconnect: {
    args: { provider: AiCodingUsageProvider };
    result: AiCodingUsageProviderState;
  };
  keychain_status: {
    args: undefined;
    result: KeychainStatus;
  };
  get_performance_snapshot: {
    args: undefined;
    result: PerformanceSnapshot;
  };
  get_host_usage_snapshot: {
    args: undefined;
    result: HostUsageSnapshot;
  };
  get_system_performance_counters: {
    args: undefined;
    result: SystemPerformanceCountersSnapshot;
  };
  pc_info_get: {
    args: undefined;
    result: PcInfoSnapshot;
  };
  pc_info_refresh: {
    args: undefined;
    result: PcInfoSnapshot;
  };
  open_windows_task_manager: {
    args: undefined;
    result: void;
  };
  restart_ssh_x_server: {
    args: undefined;
    result: unknown;
  };
  stop_ssh_x_server: {
    args: undefined;
    result: void;
  };
  create_diagnostics_bundle: {
    args: undefined;
    result: DiagnosticsBundle;
  };
  get_dont_sleep_enabled: {
    args: undefined;
    result: boolean;
  };
  set_dont_sleep_enabled: {
    args: { enabled: boolean };
    result: boolean;
  };
  get_shutdown_timer_status: {
    args: undefined;
    result: ShutdownTimerStatus | null;
  };
  schedule_shutdown_timer: {
    args: { delayMinutes: number };
    result: ShutdownTimerStatus;
  };
  cancel_shutdown_timer: {
    args: undefined;
    result: boolean;
  };
  update_tray_menu: {
    args: { snapshot: TrayMenuSnapshot };
    result: null;
  };
  update_system_file_menu: {
    args: { labels: SystemFileMenuLabels };
    result: null;
  };
  open_launch_file_picker: {
    args: undefined;
    result: null;
  };
  capture_screenshot_to_clipboard: {
    args: { request: CaptureScreenshotRequest };
    result: null;
  };
  write_screenshot_data_url_to_clipboard: {
    args: { request: { dataUrl: string } };
    result: null;
  };
  deliver_screenshot_data_url: {
    args: {
      request: { dataUrl: string };
      kind: StoredScreenshot["kind"];
    };
    result: ScreenshotCaptureResult;
  };
  capture_screenshot_for_assistant: {
    args: { request: CaptureScreenshotRequest };
    result: AssistantScreenshot;
  };
  get_screenshot_settings: {
    args: undefined;
    result: ScreenshotSettings;
  };
  update_screenshot_settings: {
    args: { request: ScreenshotSettings };
    result: ScreenshotSettings;
  };
  video_dependency_status: {
    args: undefined;
    result: VideoDependencyStatus;
  };
  start_video_recording: {
    args: {
      request: {
        mode: "region" | "window" | "fullscreen";
        frameRate: 30 | 60 | 120;
        useDirectx: boolean;
        minimizeWindow: boolean;
      };
    };
    result: VideoRecordingSession;
  };
  video_recording_status: {
    args: undefined;
    result: VideoRecordingStatus;
  };
  pause_video_recording: {
    args: undefined;
    result: null;
  };
  resume_video_recording: {
    args: undefined;
    result: null;
  };
  stop_video_recording: {
    args: undefined;
    result: CompletedVideoRecording;
  };
  allow_video_preview: {
    args: { path: string };
    result: string;
  };
  trim_video_recording: {
    args: { request: { sourcePath: string; startSeconds: number; endSeconds: number } };
    result: string;
  };
  capture_fullscreen_screenshot_for_assistant: {
    args: undefined;
    result: AssistantScreenshot;
  };
  capture_screenshot_to_library: {
    args: { request: CaptureScreenshotRequest; kind: StoredScreenshot["kind"] };
    result: ScreenshotCaptureResult;
  };
  capture_fullscreen_screenshot_to_library: {
    args: { kind: StoredScreenshot["kind"]; minimizeWindow: boolean };
    result: ScreenshotCaptureResult;
  };
  capture_active_window_screenshot_to_library: {
    args: { kind: StoredScreenshot["kind"]; minimizeWindow: boolean };
    result: ScreenshotCaptureResult;
  };
  capture_interactive_region_screenshot_to_library: {
    args: { kind: StoredScreenshot["kind"]; minimizeWindow: boolean };
    result: ScreenshotCaptureResult;
  };
  list_screenshots: {
    args: {
      request: {
        offset?: number;
        limit?: number;
        sortBy?: "name" | "date" | "type";
        sortDirection?: "asc" | "desc";
      };
    };
    result: ListScreenshotsResponse;
  };
  read_screenshot: {
    args: { id: string };
    result: FullScreenshot;
  };
  read_ephemeral_screenshot: {
    args: { path: string };
    result: EphemeralScreenshot;
  };
  save_ephemeral_screenshot: {
    args: { request: { path: string; dataUrl: string } };
    result: null;
  };
  rename_screenshot: {
    args: { id: string; newName: string };
    result: StoredScreenshot;
  };
  copy_stored_screenshot_to_clipboard: {
    args: { id: string };
    result: null;
  };
  delete_screenshot: {
    args: { id: string };
    result: null;
  };
  delete_screenshots: {
    args: { ids: string[] };
    result: null;
  };
  resize_screenshots: {
    args: {
      request: {
        ids: string[];
        mode: "exact" | "percentage";
        width?: number;
        height?: number;
        percentage?: number;
        preserveAspectRatio: boolean;
      };
    };
    result: StoredScreenshot[];
  };
  convert_screenshots: {
    args: {
      request: {
        ids: string[];
        format: "png" | "jpeg" | "webp" | "gif";
        quality: number;
      };
    };
    result: StoredScreenshot[];
  };
  optimize_screenshot_png: {
    args: { id: string; saveAsCopy: boolean };
    result: StoredScreenshot;
  };
  save_edited_screenshot: {
    args: { request: { id: string; dataUrl: string; saveAsCopy: boolean } };
    result: StoredScreenshot;
  };
  read_screenshot_draft: {
    args: { id: string };
    result: string | null;
  };
  save_screenshot_draft: {
    args: { request: { id: string; draftJson: string } };
    result: null;
  };
  delete_screenshot_draft: {
    args: { id: string };
    result: null;
  };
  clear_screenshots: {
    args: undefined;
    result: null;
  };
  open_screenshots_folder: {
    args: undefined;
    result: null;
  };
  reveal_screenshot: {
    args: { id: string };
    result: null;
  };
  open_screenshot_file: {
    args: { id: string };
    result: null;
  };
  ssh_transport_plan: {
    args: undefined;
    result: SshTransportPlan;
  };
  import_ssh_config: {
    args: { request: { content: string; folderId?: string } };
    result: SshConfigImportPreview;
  };
  parse_import_file: {
    args: { request: { path: string } };
    result: ImportFilePreview;
  };
  list_browser_bookmark_sources: {
    args: undefined;
    result: BrowserBookmarkSourcesResponse;
  };
  preview_browser_bookmark_import: {
    args: { request: { sourceId: string; selectedNodeIds: string[] } };
    result: ImportFilePreview;
  };
  scan_network_for_connections: {
    args: {
      request: {
        scanId: string;
        target: string;
        ports: number[];
      };
    };
    result: ScanNetworkResponse;
  };
  respond_ssh_host_key: {
    args: { requestId: string; accept: boolean; replace: boolean };
    result: null;
  };
  store_secret: {
    args: { request: StoreSecretRequest };
    result: null;
  };
  secret_exists: {
    args: { request: SecretReferenceRequest };
    result: SecretPresence;
  };
  delete_secret: {
    args: { request: SecretReferenceRequest };
    result: null;
  };
  read_url_credential_password: {
    args: { ownerId: string };
    result: string | null;
  };
  list_stored_credentials: {
    args: undefined;
    result: StoredCredentialSummary[];
  };
  list_connection_password_credentials: {
    args: undefined;
    result: ConnectionPasswordCredentialEntry[];
  };
  create_connection_password_credential: {
    args: {
      request: {
        connectionId: string;
        secret: string;
        label?: string;
        allowReuse?: boolean;
      };
    };
    result: Connection;
  };
  assign_connection_password_credential: {
    args: { request: { connectionId: string; credentialId: string } };
    result: Connection;
  };
  update_connection_password_credential: {
    args: {
      request: {
        credentialId: string;
        label?: string;
        username?: string;
        secret?: string;
      };
    };
    result: ConnectionPasswordCredentialEntry;
  };
  list_connection_password_credential_usage: {
    args: { request: { credentialId: string } };
    result: ConnectionPasswordCredentialUsage[];
  };
  create_standalone_connection_password_credential: {
    args: {
      request: {
        label: string;
        username: string;
        secret: string;
      };
    };
    result: ConnectionPasswordCredentialEntry;
  };
  convert_connection_password_to_credential: {
    args: {
      request: {
        connectionId: string;
        credentialId?: string;
        label?: string;
      };
    };
    result: Connection;
  };
  merge_connection_password_credentials: {
    args: {
      request: { targetCredentialId: string; sourceCredentialIds: string[] };
    };
    result: number;
  };
  unassign_connection_password_credential: {
    args: { request: { connectionId: string } };
    result: Connection;
  };
  delete_stored_credential: {
    args: { request: DeleteStoredCredentialRequest };
    result: null;
  };
  start_terminal_session: {
    args: { request: StartTerminalSessionRequest };
    result: TerminalSessionStarted;
  };
  local_shell_available: {
    args: { shell: string };
    result: boolean;
  };
  write_terminal_input: {
    args: { request: { sessionId: string; data: number[] } };
    result: null;
  };
  send_terminal_saved_password: {
    args: { request: { sessionId: string; sourceConnectionId: string } };
    result: null;
  };
  resize_terminal: {
    args: {
      request: {
        sessionId: string;
        cols: number;
        pixelHeight?: number;
        pixelWidth?: number;
        rows: number;
      };
    };
    result: null;
  };
  set_terminal_encoding: {
    args: { request: { sessionId: string; encoding: string } };
    result: null;
  };
  close_terminal_session: {
    args: { sessionId: string };
    result: null;
  };
  start_terminal_recording: {
    args: {
      request: {
        sessionId: string;
        connectionId: string;
        connectionName: string;
        initialBuffer: string;
        rows?: number;
        cols?: number;
      };
    };
    result: TerminalRecordingInfo;
  };
  stop_terminal_recording: {
    args: { sessionId: string };
    result: TerminalRecordingInfo | null;
  };
  list_terminal_recordings: {
    args: {
      request: {
        connectionId: string;
        connectionName: string;
      };
    };
    result: TerminalRecordingEntry[];
  };
  list_all_terminal_recordings: {
    args: undefined;
    result: TerminalRecordingEntry[];
  };
  search_terminal_recordings: {
    args: { query: string };
    result: string[];
  };
  prepare_terminal_recording_summary: {
    args: { path: string };
    result: TerminalRecordingSummaryInput;
  };
  save_terminal_recording_summary: {
    args: {
      request: {
        path: string;
        summary: string;
        preview: string;
        providerKind: string;
        model: string;
      };
    };
    result: null;
  };
  export_terminal_recordings: {
    args: { request: { paths: string[]; destination: string } };
    result: ExportTerminalRecordingsResult;
  };
  open_terminal_recordings_folder: {
    args: {
      request: {
        connectionId: string;
        connectionName: string;
      };
    };
    result: null;
  };
  open_terminal_recordings_root: {
    args: undefined;
    result: null;
  };
  open_terminal_recording: {
    args: { path: string };
    result: null;
  };
  list_tmux_sessions: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
      };
    };
    result: TmuxSession[];
  };
  set_tmux_mouse: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        tmuxSessionId: string;
        enabled: boolean;
      };
    };
    result: null;
  };
  scroll_tmux_pane: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        tmuxSessionId: string;
        lines: number;
      };
    };
    result: null;
  };
  close_tmux_session: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        tmuxSessionId: string;
      };
    };
    result: null;
  };
  rename_tmux_session: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        tmuxSessionId: string;
        newTmuxSessionId: string;
      };
    };
    result: null;
  };
  capture_tmux_pane: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        tmuxSessionId: string;
        bufferLines?: number;
      };
    };
    result: string;
  };
  tmux_current_path: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        tmuxSessionId: string;
      };
    };
    result: string;
  };
  list_psmux_sessions: {
    args: Record<string, never>;
    result: TmuxSession[];
  };
  close_psmux_session: {
    args: { psmuxSessionId: string };
    result: null;
  };
  rename_psmux_session: {
    args: { psmuxSessionId: string; newPsmuxSessionId: string };
    result: null;
  };
  set_psmux_mouse: {
    args: { psmuxSessionId: string; enabled: boolean };
    result: null;
  };
  inspect_ssh_system_context: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
      };
    };
    result: string;
  };
  detect_ssh_remote_os: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
        sshSocksProxy?: string;
        sshSocksProxyUsername?: string;
        sshSocksProxySecretOwnerId?: string;
        sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
      };
      sessionId?: string;
    };
    result: DetectedRemoteOs;
  };
  list_remote_loopback_ports: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
      };
      sessionId?: string;
    };
    result: RemoteLoopbackPort[];
  };
  list_remote_network_addresses: {
    args: {
      request: {
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
        sshSocksProxy?: string;
        sshSocksProxyUsername?: string;
        sshSocksProxySecretOwnerId?: string;
        sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
      };
      sessionId?: string;
    };
    result: string[];
  };
  list_local_tcp_listeners: {
    args: undefined;
    result: Array<{ address: string; port: number }>;
  };
  start_ssh_port_forward: {
    args: {
      request: {
        sessionId: string;
        host: string;
        user: string;
        port?: number;
        keyPath?: string;
        proxyJump?: string;
  sshSocksProxy?: string;
  sshSocksProxyUsername?: string;
  sshSocksProxySecretOwnerId?: string;
  sshSocksProxyInheritDefaults?: boolean;
        sshCompression?: boolean;
  sshOldProtocols?: boolean;
        authMethod?: "keyFile" | "password" | "agent";
        secretOwnerId?: string;
        passphraseOwnerId?: string;
        forwardId?: string;
        mode?: "L" | "R" | "D";
        bind?: string;
        listenPort?: number;
        destHost?: string;
        destPort?: number;
        remotePort?: number;
      };
    };
    result: SshPortForwardStarted;
  };
  close_ssh_port_forward: {
    args: { request: { forwardId: string } };
    result: null;
  };
  is_app_elevated: {
    args: undefined;
    result: boolean;
  };
  launch_elevated_terminal: {
    args: { request: { shell: string; initialDirectory?: string } };
    result: null;
  };
  start_sftp_session: {
    args: { request: StartSftpSessionRequest };
    result: SftpSessionStarted;
  };
  list_sftp_directory: {
    args: { request: { sessionId: string; path: string } };
    result: SftpDirectoryListing;
  };
  list_local_directory: {
    args: { request: { path?: string } };
    result: LocalDirectoryListing;
  };
  read_local_thumbnail: {
    args: { path: string };
    result: string | null;
  };
  list_local_places: {
    args: undefined;
    result: LocalPlacesListing;
  };
  create_local_folder: {
    args: { request: { parentPath: string; name: string } };
    result: null;
  };
  rename_local_path: {
    args: { request: { path: string; newName: string } };
    result: null;
  };
  delete_local_path: {
    args: { request: { path: string } };
    result: null;
  };
  local_path_properties: {
    args: { request: { path: string } };
    result: SftpPathProperties;
  };
  probe_file_view: {
    args: { request: { path: string } };
    result: FileViewProbe;
  };
  read_file_view_text: {
    args: { request: { path: string; maxBytes: number; fromEnd?: boolean; encoding?: string } };
    result: FileViewText;
  };
  index_file_view_text: {
    args: { request: { path: string; encoding?: string } };
    result: FileViewTextIndex;
  };
  read_file_view_text_page: {
    args: {
      request: { path: string; startOffset: number; endOffset: number; encoding?: string };
    };
    result: FileViewTextPage;
  };
  search_file_view_text: {
    args: {
      request: {
        path: string;
        query: string;
        checkpointOffsets: number[];
        totalSize: number;
        totalLines: number;
        lineStride: number;
        expectedMtimeMs: number;
        cursorLine: number;
        cursorColumn: number;
        backwards?: boolean;
        matchCase?: boolean;
        encoding?: string;
      };
    };
    result: FileViewTextSearchMatch | null;
  };
  read_file_view_bytes: {
    args: { request: { path: string; offset: number; length: number } };
    result: FileViewBytes;
  };
  write_file_view: {
    args: {
      request: { path: string; content: string; expectedMtimeMs?: number; force?: boolean };
    };
    result: FileViewWriteResult;
  };
  file_view_pdf_status: {
    args: undefined;
    result: PdfViewStatus;
  };
  render_pdf_view: {
    args: { request: { path: string; page: number; scale: number } };
    result: PdfRender;
  };
  git_detect_repo: {
    args: { request: { path: string } };
    result: GitDetect;
  };
  git_repo_overview: {
    args: { request: { repoRoot: string } };
    result: GitOverview;
  };
  git_log_graph: {
    args: { request: { repoRoot: string; limit?: number; allRefs?: boolean } };
    result: GitCommit[];
  };
  git_commit_files: {
    args: { request: { repoRoot: string; sha: string } };
    result: GitChangedFile[];
  };
  git_diff_commit: {
    args: { request: { repoRoot: string; sha: string; path: string; fullContext?: boolean } };
    result: GitDiffLine[];
  };
  git_diff_worktree: {
    args: { request: { repoRoot: string; path: string; staged?: boolean; untracked?: boolean; fullContext?: boolean } };
    result: GitDiffLine[];
  };
  git_diff_no_index: {
    args: { request: { left: string; right: string; fullContext?: boolean } };
    result: GitDiffLine[];
  };
  create_compare_temp_dir: {
    args: undefined;
    result: string;
  };
  compare_folders: {
    args: { request: { left: string; right: string } };
    result: FolderCompareResult;
  };
  copy_local_path_to: {
    args: { request: { sourcePath: string; destinationPath: string } };
    result: SftpTransferResult;
  };
  git_status: {
    args: { request: { repoRoot: string } };
    result: GitStatus;
  };
  git_stage: {
    args: { request: { repoRoot: string; paths: string[] } };
    result: string;
  };
  git_unstage: {
    args: { request: { repoRoot: string; paths: string[] } };
    result: string;
  };
  git_stage_all: {
    args: { request: { repoRoot: string } };
    result: string;
  };
  git_unstage_all: {
    args: { request: { repoRoot: string } };
    result: string;
  };
  git_commit: {
    args: { request: { repoRoot: string; message: string; amend?: boolean } };
    result: string;
  };
  git_checkout: {
    args: { request: { repoRoot: string; reference: string } };
    result: string;
  };
  git_create_branch: {
    args: {
      request: { repoRoot: string; name: string; startPoint?: string; checkout?: boolean };
    };
    result: string;
  };
  git_delete_branch: {
    args: { request: { repoRoot: string; name: string; force?: boolean } };
    result: string;
  };
  git_rename_branch: {
    args: { request: { repoRoot: string; name: string; newName: string } };
    result: string;
  };
  git_create_tag: {
    args: { request: { repoRoot: string; name: string; sha?: string; message?: string } };
    result: string;
  };
  git_merge: {
    args: { request: { repoRoot: string; reference: string } };
    result: string;
  };
  git_cherry_pick: {
    args: { request: { repoRoot: string; sha: string } };
    result: string;
  };
  git_revert: {
    args: { request: { repoRoot: string; sha: string } };
    result: string;
  };
  git_stash_push: {
    args: { request: { repoRoot: string; message?: string; includeUntracked?: boolean } };
    result: string;
  };
  git_stash_pop: {
    args: { request: { repoRoot: string; index?: number } };
    result: string;
  };
  git_stash_apply: {
    args: { request: { repoRoot: string; index?: number } };
    result: string;
  };
  git_stash_drop: {
    args: { request: { repoRoot: string; index?: number } };
    result: string;
  };
  git_fetch: {
    args: { request: { repoRoot: string; remote?: string; prune?: boolean } };
    result: string;
  };
  git_pull: {
    args: { request: { repoRoot: string; remote?: string; branch?: string; rebase?: boolean } };
    result: string;
  };
  git_push: {
    args: {
      request: {
        repoRoot: string;
        remote?: string;
        branch?: string;
        force?: boolean;
        setUpstream?: boolean;
      };
    };
    result: string;
  };
  git_discard: {
    args: { request: { repoRoot: string; paths: string[]; untracked?: string[] } };
    result: string;
  };
  git_reset: {
    args: { request: { repoRoot: string; sha: string; mode?: string } };
    result: string;
  };
  git_worktree_list: {
    args: { request: { repoRoot: string } };
    result: GitWorktree[];
  };
  git_worktree_add: {
    args: { request: { repoRoot: string; path: string; reference?: string } };
    result: string;
  };
  git_worktree_remove: {
    args: { request: { repoRoot: string; path: string; force?: boolean } };
    result: string;
  };
  open_filesystem_path: {
    args: { path: string };
    result: null;
  };
  copy_local_path: {
    args: { request: { sourcePath: string; destinationDirectory: string } };
    result: SftpTransferResult;
  };
  move_local_path: {
    args: { request: { sourcePath: string; destinationDirectory: string } };
    result: SftpTransferResult;
  };
  set_local_file_clipboard: {
    args: { request: { operation: LocalFileClipboardOperation; paths: string[] } };
    result: null;
  };
  read_local_file_clipboard: {
    args: undefined;
    result: LocalFileClipboard | null;
  };
  upload_sftp_path: {
    args: {
      request: {
        sessionId: string;
        transferId: string;
        localPath: string;
        remoteDirectory: string;
        overwriteBehavior: SftpSettings["overwriteBehavior"];
      };
    };
    result: SftpTransferResult;
  };
  download_sftp_path: {
    args: {
      request: {
        sessionId: string;
        transferId: string;
        remotePath: string;
        localDirectory: string;
        overwriteBehavior: SftpSettings["overwriteBehavior"];
      };
    };
    result: SftpTransferResult;
  };
  cancel_sftp_transfer: {
    args: { request: { transferId: string } };
    result: null;
  };
  create_sftp_folder: {
    args: { request: { sessionId: string; parentPath: string; name: string } };
    result: null;
  };
  rename_sftp_path: {
    args: { request: { sessionId: string; path: string; newName: string } };
    result: null;
  };
  delete_sftp_path: {
    args: { request: { sessionId: string; path: string } };
    result: null;
  };
  sftp_path_properties: {
    args: { request: { sessionId: string; path: string } };
    result: SftpPathProperties;
  };
  update_sftp_path_properties: {
    args: {
      request: {
        sessionId: string;
        path: string;
        permissions?: string;
        uid?: number;
        gid?: number;
      };
    };
    result: SftpPathProperties;
  };
  close_sftp_session: {
    args: { sessionId: string };
    result: null;
  };
  start_ftp_session: {
    args: { request: StartFtpSessionRequest };
    result: FtpSessionStarted;
  };
  list_ftp_directory: {
    args: { request: { sessionId: string; path: string } };
    result: FtpDirectoryListing;
  };
  upload_ftp_path: {
    args: {
      request: {
        sessionId: string;
        transferId: string;
        localPath: string;
        remoteDirectory: string;
        overwriteBehavior: SftpSettings["overwriteBehavior"];
      };
    };
    result: FtpTransferResult;
  };
  download_ftp_path: {
    args: {
      request: {
        sessionId: string;
        transferId: string;
        remotePath: string;
        localDirectory: string;
        overwriteBehavior: SftpSettings["overwriteBehavior"];
      };
    };
    result: FtpTransferResult;
  };
  cancel_ftp_transfer: {
    args: { request: { transferId: string } };
    result: null;
  };
  create_ftp_folder: {
    args: { request: { sessionId: string; parentPath: string; name: string } };
    result: null;
  };
  rename_ftp_path: {
    args: { request: { sessionId: string; path: string; newName: string } };
    result: null;
  };
  delete_ftp_path: {
    args: { request: { sessionId: string; path: string } };
    result: null;
  };
  ftp_path_properties: {
    args: { request: { sessionId: string; path: string } };
    result: FtpPathProperties;
  };
  close_ftp_session: {
    args: { sessionId: string };
    result: null;
  };
  start_cloud_storage_session: {
    args: {
      request: {
        sessionId?: string;
        title: string;
        host: string;
        user: string;
        secretOwnerId?: string | null;
        password?: string;
        path?: string;
        options: CloudStorageOptions;
      };
    };
    result: CloudStorageSessionStarted;
  };
  list_cloud_storage_directory: {
    args: { request: { sessionId: string; path: string } };
    result: CloudStorageDirectoryListing;
  };
  upload_cloud_storage_path: {
    args: {
      request: {
        sessionId: string;
        transferId: string;
        localPath: string;
        remoteDirectory: string;
        overwriteBehavior: SftpSettings["overwriteBehavior"];
      };
    };
    result: CloudStorageTransferResult;
  };
  download_cloud_storage_path: {
    args: {
      request: {
        sessionId: string;
        transferId: string;
        remotePath: string;
        localDirectory: string;
        overwriteBehavior: SftpSettings["overwriteBehavior"];
      };
    };
    result: CloudStorageTransferResult;
  };
  cancel_cloud_storage_transfer: {
    args: { request: { transferId: string } };
    result: null;
  };
  create_cloud_storage_folder: {
    args: { request: { sessionId: string; parentPath: string; name: string } };
    result: null;
  };
  rename_cloud_storage_path: {
    args: { request: { sessionId: string; path: string; newName: string } };
    result: null;
  };
  delete_cloud_storage_path: {
    args: { request: { sessionId: string; path: string } };
    result: null;
  };
  cloud_storage_path_properties: {
    args: { request: { sessionId: string; path: string } };
    result: CloudStoragePathProperties;
  };
  close_cloud_storage_session: {
    args: { sessionId: string };
    result: null;
  };
  start_webview_session: {
    args: { request: StartWebviewSessionRequest };
    result: WebviewSessionStarted;
  };
  update_webview_bounds: {
    args: { request: UpdateWebviewBoundsRequest };
    result: null;
  };
  set_webview_visibility: {
    args: { request: SetWebviewVisibilityRequest };
    result: null;
  };
  focus_webview_session: {
    args: { request: WebviewSimpleRequest };
    result: null;
  };
  webview_navigate: {
    args: { request: WebviewNavigateRequest };
    result: null;
  };
  webview_reload: {
    args: { request: WebviewSimpleRequest };
    result: null;
  };
  webview_go_back: {
    args: { request: WebviewSimpleRequest };
    result: null;
  };
  webview_go_forward: {
    args: { request: WebviewSimpleRequest };
    result: null;
  };
  fill_webview_credential: {
    args: { request: FillWebviewCredentialRequest };
    result: null;
  };
  capture_webview_credential: {
    args: { request: WebviewCaptureCredentialRequest };
    result: null;
  };
  request_webview_page_capture_state: {
    args: { request: WebviewPageCaptureStateRequest };
    result: null;
  };
  close_webview_session: {
    args: { request: WebviewSimpleRequest };
    result: null;
  };
  list_custom_modules: {
    args: undefined;
    result: InstalledCustomModule[];
  };
  inspect_custom_module_package: {
    args: { path: string };
    result: CustomModulePackageReview;
  };
  install_custom_module_from_file: {
    args: { path: string; expectedSha256: string };
    result: InstalledCustomModule;
  };
  list_custom_module_catalog: {
    args: undefined;
    result: CustomModuleCatalogEntry[];
  };
  refresh_custom_module_catalog: {
    args: undefined;
    result: CustomModuleCatalogEntry[];
  };
  install_custom_module_from_catalog: {
    args: { moduleId: string; version: string };
    result: InstalledCustomModule;
  };
  cancel_custom_module_download: {
    args: { moduleId: string };
    result: null;
  };
  set_custom_module_enabled: {
    args: { moduleId: string; enabled: boolean };
    result: null;
  };
  read_custom_module_license_file: {
    args: { moduleId: string; notices: boolean };
    result: string;
  };
  rollback_custom_module: {
    args: { moduleId: string };
    result: InstalledCustomModule;
  };
  uninstall_custom_module: {
    args: { moduleId: string; deleteData: boolean };
    result: null;
  };
  get_custom_module_data_usage: {
    args: { moduleId: string };
    result: import("../modules/custom-modules/types").CustomModuleDataUsage;
  };
  clear_custom_module_data: {
    args: { moduleId: string };
    result: null;
  };
  start_custom_module: {
    args: { request: StartCustomModuleRequest };
    result: CustomModuleSessionStarted;
  };
  update_custom_module_bounds: {
    args: {
      request: {
        sessionId: string;
        x: number;
        y: number;
        width: number;
        height: number;
      };
    };
    result: null;
  };
  set_custom_module_visibility: {
    args: { sessionId: string; visible: boolean };
    result: null;
  };
  update_custom_module_context: {
    args: { request: { sessionId: string; theme: string; locale: string } };
    result: null;
  };
  close_custom_module: {
    args: { sessionId: string };
    result: null;
  };
  resolve_custom_module_secret_prompt: {
    args: { request: { requestId: string; secret: string | null } };
    result: boolean;
  };
  start_rdp_session: {
    args: { request: StartRdpSessionRequest };
    result: RdpSessionStarted;
  };
  update_rdp_bounds: {
    args: { request: UpdateRdpBoundsRequest };
    result: null;
  };
  set_rdp_visibility: {
    args: { request: SetRdpVisibilityRequest };
    result: null;
  };
  enter_rdp_fullscreen: {
    args: { request: EnterRdpFullscreenRequest };
    result: "applied" | "skipped";
  };
  get_rdp_startup_fullscreen_state: {
    args: undefined;
    result: RdpStartupFullscreenState;
  };
  exit_rdp_fullscreen: {
    args: { request: RdpSimpleRequest };
    result: null;
  };
  sync_rdp_display_size: {
    args: { request: SyncRdpDisplaySizeRequest };
    result: RdpDisplaySizeSync;
  };
  close_rdp_session: {
    args: { request: RdpSimpleRequest };
    result: null;
  };
  get_rdp_session_status: {
    args: { request: RdpSimpleRequest };
    result: RdpSessionStatus;
  };
  send_rdp_ctrl_alt_delete: {
    args: { request: RdpSimpleRequest };
    result: null;
  };
  send_rdp_text: {
    args: { request: SendRdpTextRequest };
    result: RdpTextSent;
  };
  send_rdp_key_press: {
    args: { request: SendRdpKeyPressRequest };
    result: null;
  };
  send_rdp_mouse_click: {
    args: { request: SendRdpMouseClickRequest };
    result: null;
  };
  start_vnc_session: {
    args: { request: StartVncSessionRequest };
    result: VncSessionStarted;
  };
  send_vnc_pointer_event: {
    args: { request: VncPointerEventRequest };
    result: null;
  };
  send_vnc_key_event: {
    args: { request: VncKeyEventRequest };
    result: null;
  };
  refresh_vnc_session: {
    args: { request: VncSimpleRequest };
    result: null;
  };
  read_vnc_frame: {
    args: { request: VncFrameRequest };
    result: ArrayBuffer;
  };
  acknowledge_vnc_frame: {
    args: { request: VncFrameRequest };
    result: null;
  };
  close_vnc_session: {
    args: { request: VncSimpleRequest };
    result: null;
  };
  get_vnc_session_status: {
    args: { request: VncSimpleRequest };
    result: VncSessionStatus;
  };
  send_vnc_ctrl_alt_delete: {
    args: { request: VncSimpleRequest };
    result: null;
  };
  start_rdp_client_session: {
    args: { request: StartRdpClientSessionRequest };
    result: RdpClientSessionStarted;
  };
  send_rdp_client_pointer_event: {
    args: { request: RdpClientPointerEventRequest };
    result: null;
  };
  send_rdp_client_key_event: {
    args: { request: RdpClientKeyEventRequest };
    result: null;
  };
  send_rdp_client_text: {
    args: { request: RdpClientTextRequest };
    result: null;
  };
  send_rdp_client_clipboard_text: {
    args: { request: RdpClientTextRequest };
    result: null;
  };
  paste_rdp_client_clipboard: {
    args: { request: RdpClientSimpleRequest };
    result: null;
  };
  send_rdp_client_ctrl_alt_delete: {
    args: { request: RdpClientSimpleRequest };
    result: null;
  };
  refresh_rdp_client_session: {
    args: { request: RdpClientSimpleRequest };
    result: null;
  };
  close_rdp_client_session: {
    args: { request: RdpClientSimpleRequest };
    result: null;
  };
  get_rdp_client_session_status: {
    args: { request: RdpClientSimpleRequest };
    result: RdpClientSessionStatus;
  };
  dashboard_load_state: {
    args: undefined;
    result: DashboardLoadState;
  };
  dashboard_create_view: {
    args: { title: string; gridDensity?: GridDensity };
    result: DashboardView;
  };
  dashboard_update_view: {
    args: { id: string; patch: ViewPatch };
    result: DashboardView;
  };
  dashboard_remove_view: {
    args: { id: string };
    result: null;
  };
  dashboard_reorder_views: {
    args: { orderedIds: string[] };
    result: null;
  };
  dashboard_add_instance: {
    args: {
      viewId: string; kind: WidgetKind; sourceId: string;
      preset: WidgetPreset; accentName: AccentName; iconName: IconName;
      gridX: number; gridY: number; gridW: number; gridH: number;
    };
    result: DashboardWidgetInstance;
  };
  dashboard_update_instance: {
    args: { id: string; patch: InstancePatch };
    result: DashboardWidgetInstance;
  };
  dashboard_read_widget_secret: {
    args: { instanceId: string; key: string };
    result: string | null;
  };
  dashboard_remove_instance: {
    args: { id: string };
    result: null;
  };
  dashboard_apply_layout: {
    args: { viewId: string; layout: LayoutEntry[] };
    result: null;
  };
  dashboard_create_widget: {
    args: {
      viewId: string; title: string; summary: string;
      category: string; body: unknown; settingsSchema?: unknown;
      preset: WidgetPreset; accentName: AccentName; iconName: IconName;
      gridX: number; gridY: number; gridW: number; gridH: number;
    };
    result: { customWidget: DashboardCustomWidget; instance: DashboardWidgetInstance };
  };
  dashboard_create_custom_widget: {
    args: {
      title: string; summary: string;
      category: string; bodyJson: string; settingsSchemaJson?: string; createdBy: "user" | "agent" | "imported";
    };
    result: DashboardCustomWidget;
  };
  dashboard_update_custom_widget: {
    args: { id: string; patch: CustomWidgetPatch };
    result: DashboardCustomWidget;
  };
  dashboard_remove_custom_widget: {
    args: { id: string; forceDeleteInstances: boolean };
    result: null;
  };
  export_dashboard_widgets: {
    args: { path: string; ids: string[] };
    result: number;
  };
  import_dashboard_widgets: {
    args: { path: string };
    result: DashboardCustomWidget[];
  };
  import_dashboard_widgets_json: {
    args: { rawJson: string };
    result: DashboardCustomWidget[];
  };
  dashboard_reset: {
    args: undefined;
    result: null;
  };
  dashboard_import_background_image: {
    args: { sourcePath: string };
    result: string;
  };
  dashboard_load_background_image: {
    args: { file: string };
    result: { dataUrl?: string; path?: string };
  };
  mcp_list_servers: {
    args: undefined;
    result: McpServer[];
  };
  mcp_create_server: {
    args: { request: McpCreateServerRequest };
    result: McpServer;
  };
  mcp_update_server: {
    args: { request: McpUpdateServerRequest };
    result: McpServer;
  };
  mcp_delete_server: {
    args: { id: string };
    result: null;
  };
  mcp_refresh_tools: {
    args: { id: string };
    result: McpServer;
  };
  mcp_call_tool: {
    args: { serverIdOrName: string; toolName: string; arguments: unknown };
    result: McpCallResult;
  };
  list_manual_chapters: {
    args: undefined;
    result: ManualChapter[];
  };
  read_manual_chapter: {
    args: { filename: string };
    result: string;
  };
  network_dns_lookup: {
    args: { host: string; recordType?: string };
    result: { records: Array<{ type: string; value: string; ttl?: number; priority?: number }>; resolverMs: number };
  };
  network_tcp_check: {
    args: { host: string; port: number; timeoutMs?: number };
    result: { open: boolean; rttMs?: number; error?: NetError };
  };
  network_interfaces: {
    args: undefined;
    result: Array<{ name: string; mac?: string; addresses: Array<{ ip: string; family: "v4" | "v6"; cidr?: number }>; isLoopback: boolean; isUp: boolean }>;
  };
  network_profiles_snapshot: {
    args: undefined;
    result: NetworkProfilesSnapshot;
  };
  network_profiles_apply: {
    args: { request: ApplyNetworkProfileRequest };
    result: null;
  };
  network_wol: {
    args: { mac: string; broadcast?: string; port?: number };
    result: { sent: boolean };
  };
  network_whois: {
    args: { domain: string };
    result: { raw: string; parsed?: Record<string, string> };
  };
  network_ping_start: {
    args: { args: { subscriptionId: string; host: string; count?: number; intervalMs?: number; timeoutMs?: number; ttl?: number; size?: number; fallbackTcpPort?: number } };
    result: void;
  };
  network_port_scan_start: {
    args: { args: { subscriptionId: string; host: string; ports: number[]; concurrency?: number; timeoutMs?: number; jitterMs?: number } };
    result: void;
  };
  network_stream_cancel: {
    args: { subscriptionId: string };
    result: void;
  };
  watchdog_create: {
    args: { config: import("../watchdog/types").WatchdogConfig };
    result: import("../watchdog/types").WatchdogSummary;
  };
  watchdog_list: {
    args: undefined;
    result: import("../watchdog/types").WatchdogSummary[];
  };
  watchdog_cancel: {
    args: { id: string };
    result: void;
  };
  watchdog_get_report: {
    args: { id: string };
    result: import("../watchdog/types").WatchdogReport;
  };
  watchdog_record_intervention: {
    args: { id: string; record: import("../watchdog/types").WatchdogInterventionRecord };
    result: void;
  };
  installer_load_catalog: {
    args: { forceRefresh?: boolean };
    result: import("../modules/installer/types").Catalog;
  };
  installer_detect_all: {
    args: undefined;
    result: Record<string, import("../modules/installer/types").DetectedState>;
  };
  installer_load_detection_cache: {
    args: undefined;
    result: Record<string, import("../modules/installer/types").DetectedState>;
  };
  installer_detect_all_streaming: {
    args: undefined;
    result: void;
  };
  installer_redetect: {
    args: { toolId: string };
    result: import("../modules/installer/types").DetectedState;
  };
  installer_check_latest_versions: {
    args: { toolIds: string[] };
    /// Fire-and-forget: results stream as `checkResult` events on
    /// installer://progress. Backend returns after starting the worker.
    result: void;
  };
  installer_install_recipe: {
    args: {
      toolId: string;
      options?: import("../modules/installer/types").InstallOptions;
    };
    result: void;
  };
  installer_uninstall_recipe: {
    args: { toolId: string };
    result: void;
  };
  installer_cancel: {
    args: { toolId: string };
    result: void;
  };
  installer_run_web_ui: {
    args: { toolId: string };
    result: void;
  };
  installer_open_terminal_launcher: {
    // `path` opens the terminal in a remembered/chosen project folder for
    // directory-scoped coding agents. `execute` immediately runs allow-listed
    // coding agents; other CLI launchers keep an editable command prefill.
    args: {
      toolId: string;
      path?: string;
      arguments?: string;
      execute?: boolean;
    };
    result: void;
  };
  installer_launch_app: {
    args: { toolId: string; customPath?: string };
    result: boolean;
  };
  installer_list_quick_launch: {
    args: { toolId: string };
    result: import("../modules/installer/types").QuickLaunchEntry[];
  };
  installer_launch_quick_command: {
    args: { toolId: string; command: string };
    result: void;
  };
  installer_open_quick_launch_terminal: {
    args: { toolId: string };
    result: void;
  };
  installer_get_web_ui_status: {
    args: { toolId: string };
    result: import("../modules/installer/types").ManagedWebUiStatus;
  };
  installer_stop_web_ui: {
    args: { toolId: string };
    result: void;
  };
  installer_install_service: {
    args: { toolId: string };
    result: void;
  };
  installer_remove_service: {
    args: { toolId: string };
    result: void;
  };
  installer_get_state: {
    args: undefined;
    result: import("../modules/installer/types").ToolState[];
  };
  installer_set_pinned: {
    args: { toolId: string; pinned: boolean };
    result: void;
  };
  installer_wsl_list_distros: {
    args: undefined;
    result: import("../modules/installer/types").WslDistroInfo[];
  };
  installer_wsl_list_online: {
    args: undefined;
    result: import("../modules/installer/types").WslOnlineDistro[];
  };
  installer_wsl_set_default: {
    args: { distro: string };
    result: void;
  };
  installer_wsl_unregister: {
    args: { distro: string };
    result: void;
  };
  installer_wsl_install: {
    args: { distro: string };
    result: void;
  };
};

export { CREDENTIAL_UNLOCK_REQUIRED_EVENT, isCredentialUnlockRequiredError };

export interface ManualChapter {
  slug: string;
  order: number;
  filename: string;
  title: string;
}

export interface McpServer {
  id: string;
  name: string;
  url: string;
  headers: Record<string, string>;
  secretHeaderName: string | null;
  secretValueTemplate: string | null;
  hasSecret: boolean;
  tools: unknown;
  toolsFetchedAt: string | null;
  lastStatus: "ok" | "unreachable" | "auth_error" | "protocol_error" | "unknown";
  lastError: string | null;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface McpCreateServerRequest {
  name: string;
  url: string;
  headers?: Record<string, string>;
  secretHeaderName?: string;
  secretValueTemplate?: string;
  secret?: string;
}

export interface McpUpdateServerRequest {
  id: string;
  name?: string;
  url?: string;
  headers?: Record<string, string>;
  secretHeaderName?: string | null;
  secretValueTemplate?: string | null;
  secret?: string | null;
}

export interface McpCallResult {
  content: unknown;
  isError: boolean;
}

export type McpCommandError =
  | { kind: "validation"; reason: string }
  | { kind: "notFound" }
  | { kind: "duplicateName" }
  | { kind: "keychainUnavailable" }
  | { kind: "network"; message: string }
  | { kind: "protocol"; message: string }
  | { kind: "authError"; message: string }
  | { kind: "internal"; message: string };

export function describeMcpError(error: unknown): string {
  if (error && typeof error === "object" && "kind" in error) {
    const err = error as McpCommandError;
    switch (err.kind) {
      case "validation":
        return err.reason;
      case "notFound":
        return i18next.t("settings.mcpErrorNotFound");
      case "duplicateName":
        return i18next.t("settings.mcpErrorDuplicateName");
      case "keychainUnavailable":
        return i18next.t("settings.mcpErrorKeychain");
      case "network":
      case "protocol":
      case "authError":
      case "internal":
        return err.message;
    }
  }
  return error instanceof Error ? error.message : String(error);
}

export function invokeCommand<Name extends keyof CommandMap>(
  name: Name,
  args?: CommandMap[Name]["args"],
): Promise<CommandMap[Name]["result"]> {
  if (!isTauriRuntime()) {
    return Promise.reject(new Error("Tauri runtime unavailable"));
  }

  return invoke<CommandMap[Name]["result"]>(name, args).catch((error) => {
    notifyCredentialUnlockRequired(error);
    throw error;
  });
}

function notifyCredentialUnlockRequired(error: unknown) {
  if (isCredentialUnlockRequiredError(error)) {
    dispatchCredentialUnlockRequired();
  }
}

export async function selectInstallerGuiLauncherFile(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: false,
    filters: [
      {
        name: options.filterName,
        extensions: ["exe", "com", "bat", "cmd", "lnk"],
      },
    ],
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectCustomModulePackage(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }
  const selectedPath = await openDialog({
    directory: false,
    filters: [{ name: options.filterName, extensions: ["kkmod"] }],
    multiple: false,
    title: options.title,
  });
  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectSettingsImportFile(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: false,
    filters: [{ name: options.filterName, extensions: ["zip"] }],
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectSettingsExportFile(options: {
  title: string;
  filterName: string;
  defaultFilename: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await saveDialog({
    defaultPath: options.defaultFilename,
    filters: [{ name: options.filterName, extensions: ["zip"] }],
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectTerminalRecordingsExportFile(options: {
  title: string;
  filterName: string;
  defaultFilename: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await saveDialog({
    defaultPath: options.defaultFilename,
    filters: [{ name: options.filterName, extensions: ["zip"] }],
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectWidgetExportFile(options: {
  title: string;
  filterName: string;
  defaultFilename: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await saveDialog({
    defaultPath: options.defaultFilename,
    filters: [{ name: options.filterName, extensions: ["kkwidget"] }],
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectWidgetImportFile(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: false,
    filters: [{ name: options.filterName, extensions: ["kkwidget"] }],
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectAndReadWidgetImportFile(options: {
  title: string;
  filterName: string;
}): Promise<{ path: string; name: string; text: string } | null> {
  const path = await selectWidgetImportFile(options);
  if (!path) {
    return null;
  }
  const text = await invokeCommand("read_dashboard_widget_import_file", { path });
  const name = path.split(/[/\\]/).pop() ?? path;
  return { path, name, text };
}

export async function selectSelectiveExportFile(options: {
  title: string;
  filterName: string;
  defaultFilename: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await saveDialog({
    defaultPath: options.defaultFilename,
    filters: [{ name: options.filterName, extensions: ["kkbackup"] }],
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectPortableDestination(options: { title: string }) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: true,
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectSelectiveImportFile(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: false,
    filters: [{ name: options.filterName, extensions: ["kkbackup"] }],
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectSettingsBackupImportFile(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: false,
    filters: [{ name: options.filterName, extensions: ["kkbackup", "zip"] }],
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectConnectionImportFile() {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: false,
    multiple: false,
    title: i18next.t("connections.import.title"),
    filters: [
      {
        name: i18next.t("connections.import.fromFileTitle"),
        extensions: ["csv", "tsv", "txt", "rdg", "mxtsessions", "reg", "config"],
      },
      { name: i18next.t("common.allFilesFilter"), extensions: ["*"] },
    ],
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectIpamImportFile(options: {
  title: string;
  filterName: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }
  const selectedPath = await openDialog({
    directory: false,
    multiple: false,
    title: options.title,
    filters: [
      { name: options.filterName, extensions: ["csv", "tsv", "xlsx"] },
      { name: i18next.t("common.allFilesFilter"), extensions: ["*"] },
    ],
  });
  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function readUtf8File(path: string): Promise<string> {
  return new TextDecoder().decode(await readFile(path));
}

export async function selectAndReadSyntaxHighlightIni(options: {
  title: string;
  filterName: string;
}): Promise<{ path: string; name: string; text: string } | null> {
  if (!isTauriRuntime()) return null;
  const selectedPath = await openDialog({
    directory: false,
    multiple: false,
    filters: [{ name: options.filterName, extensions: ["ini"] }],
    title: options.title,
  });
  if (!selectedPath || Array.isArray(selectedPath)) return null;
  return {
    path: selectedPath,
    name: selectedPath.split(/[/\\]/).pop() ?? selectedPath,
    text: await readUtf8File(selectedPath),
  };
}

export async function localFileSize(path: string): Promise<number> {
  return (await stat(path)).size;
}

export async function selectAppLauncherFile(options: {
  title: string;
  filterName: string;
  allFilesFilterName: string;
  kind: "app" | "file";
}) {
  if (!isTauriRuntime()) {
    return null;
  }
  if (await isMacAppStoreBuild()) {
    const paths = await invokeCommand("app_store_file_access", { request: {
      action: "select", title: options.title, directory: options.kind === "app" ? undefined : false,
    } });
    return paths[0] ?? null;
  }

  // Native pickers grey out everything that does not match a filter, so the
  // extension list must be platform-specific. macOS apps are `.app` bundles
  // (treated as selectable files by the native panel), Windows uses executable
  // extensions, and Linux executables generally have no extension at all. For
  // the "file" kind we pass no filter so every file stays selectable — a
  // wildcard `*` filter greys out all files on macOS.
  let filters: WidgetFilePickFilter[] | undefined;
  let defaultPath: string | undefined;
  if (options.kind === "app") {
    if (isMacPlatform()) {
      filters = [{ name: options.filterName, extensions: ["app"] }];
      // macOS apps live in /Applications; open there so the `.app` bundles are
      // immediately visible instead of dropping the user in their home folder.
      defaultPath = "/Applications";
    } else if (isWindowsPlatform()) {
      filters = [
        {
          name: options.filterName,
          extensions: ["exe", "lnk", "bat", "cmd", "ps1"],
        },
      ];
    } else {
      // Linux executables have no canonical extension; allow any file.
      filters = undefined;
    }
  } else {
    filters = undefined;
    if (isMacPlatform()) {
      // Documents is where users keep the files they tend to pin; open there
      // instead of the home folder. Best-effort — fall back to the default
      // location if the path can't be resolved.
      defaultPath = (await documentDir().catch(() => undefined)) || undefined;
    }
  }

  const selectedPath = await openDialog({
    directory: false,
    defaultPath,
    filters,
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectInstallerLaunchFolder(options: {
  title: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }

  const selectedPath = await openDialog({
    directory: true,
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectAppLauncherFolder(options: {
  title: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }
  if (await isMacAppStoreBuild()) {
    const paths = await invokeCommand("app_store_file_access", { request: {
      action: "select", title: options.title, directory: true,
    } });
    return paths[0] ?? null;
  }

  const selectedPath = await openDialog({
    directory: true,
    multiple: false,
    title: options.title,
  });

  return typeof selectedPath === "string" ? selectedPath : null;
}

// Mac App Store builds run inside the App Sandbox, where a path is only a hint
// unless it carries a security-scoped grant. The system dialog grants access for
// the current session only, so a path saved in Settings or on a Connection stops
// resolving after a relaunch. Route every selector whose result is persisted
// through the App Store panel instead, which stores a grant alongside the path;
// other builds keep the normal Tauri dialog.
async function selectPersistentPath(options: {
  title: string;
  directory: boolean;
  defaultPath?: string;
  filters?: WidgetFilePickFilter[];
}): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  if (await isMacAppStoreBuild()) {
    const paths = await invokeCommand("app_store_file_access", { request: {
      action: "select",
      title: options.title,
      directory: options.directory,
      path: options.defaultPath,
    } });
    return paths[0] ?? null;
  }
  const selectedPath = await openDialog({
    defaultPath: options.defaultPath,
    directory: options.directory,
    multiple: false,
    title: options.title,
    ...(options.filters ? { filters: options.filters } : {}),
  });
  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function selectRdpSharedFolder(options: {
  defaultPath?: string;
  title: string;
}) {
  return selectPersistentPath({ ...options, directory: true });
}

export async function selectKeyFile(defaultPath?: string) {
  return selectPersistentPath({
    defaultPath,
    directory: false,
    title: i18next.t("terminal.selectKeyFile"),
  });
}

export async function selectAndReadSshConfigFile(): Promise<{ path: string; content: string } | null> {
  if (!isTauriRuntime()) {
    return null;
  }

  const home = await homeDir().catch(() => "");
  const separator = isWindowsPlatform() ? "\\" : "/";
  const defaultPath = home ? `${home.replace(/[\\/]$/, "")}${separator}.ssh${separator}config` : undefined;
  let path = defaultPath && await exists(defaultPath).catch(() => false) ? defaultPath : undefined;

  if (!path) {
    const selectedPath = await openDialog({
      defaultPath: home || undefined,
      directory: false,
      multiple: false,
      title: i18next.t("connections.importSshConfig"),
      filters: [
        { name: i18next.t("connections.sshConfigFile"), extensions: ["config", "txt"] },
        { name: i18next.t("common.allFilesFilter"), extensions: ["*"] },
      ],
    });
    path = typeof selectedPath === "string" ? selectedPath : undefined;
  }

  if (!path) {
    return null;
  }

  const content = new TextDecoder().decode(await readFile(path));
  return { path, content };
}

export async function selectFileViewPath(options: { title: string; defaultPath?: string }) {
  return selectPersistentPath({ ...options, directory: false });
}

export async function saveTextFile(defaultFilename: string, contents: string) {
  if (isTauriRuntime()) {
    try {
      const path = await saveDialog({
        defaultPath: defaultFilename,
        filters: [
          { name: i18next.t("terminal.logFiles"), extensions: ["log"] },
          { name: i18next.t("terminal.textFiles"), extensions: ["txt"] },
        ],
        title: i18next.t("terminal.saveDialog"),
      });

      if (!path) {
        return null;
      }

      await writeTextFile(path, contents);
      return path;
    } catch (error) {
      if (!canUseBrowserSaveDialog()) {
        throw error;
      }
    }
  }

  return saveTextFileWithBrowserPicker(defaultFilename, contents);
}

export async function confirmNativeDialog(
  message: string,
  options?: ConfirmDialogOptions,
) {
  if (!isTauriRuntime()) {
    return null;
  }

  return confirmDialog(message, options);
}

async function saveTextFileWithBrowserPicker(
  defaultFilename: string,
  contents: string,
) {
  const picker = (window as WindowWithSavePicker).showSaveFilePicker;
  if (!picker) {
    throw new Error(i18next.t("terminal.noSaveDialog"));
  }

  try {
    const handle = await picker({
      suggestedName: defaultFilename,
      types: [
        {
          accept: { "text/plain": [".log", ".txt"] },
          description: i18next.t("terminal.logFiles"),
        },
      ],
    });
    const writable = await handle.createWritable();
    await writable.write(contents);
    await writable.close();
    return defaultFilename;
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") {
      return null;
    }
    throw error;
  }
}

function canUseBrowserSaveDialog() {
  if (typeof window === "undefined") {
    return false;
  }

  return (
    typeof (window as WindowWithSavePicker).showSaveFilePicker === "function"
  );
}

export function isTauriRuntime() {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in
      (window as Window & { __TAURI_INTERNALS__?: unknown })
  );
}

export async function getAppVersion() {
  if (!isTauriRuntime()) {
    return "";
  }
  return getTauriAppVersion();
}

export async function isMainWindowMaximized() {
  if (!isTauriRuntime()) {
    return false;
  }
  return getCurrentWindow().isMaximized();
}

export async function minimizeMainWindow() {
  if (!isTauriRuntime()) {
    return;
  }
  await invokeCommand("minimize_main_window");
}

export async function restoreMainWindow() {
  if (!isTauriRuntime()) {
    return;
  }
  await invokeCommand("restore_main_window");
}

export async function toggleMaximizeMainWindow() {
  if (!isTauriRuntime()) {
    return;
  }
  await getCurrentWindow().toggleMaximize();
}

export async function closeMainWindow() {
  if (!isTauriRuntime()) {
    return;
  }
  await getCurrentWindow().close();
}

export type DisplayMonitor = {
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor: number;
  isPrimary: boolean;
};

export type RemoteFullscreenMonitorMode = "current" | "named" | "span";

export type OpenRemoteFullscreenParams = {
  sessionId: string;
  connectionId: string;
  kind: "rdp" | "vnc";
  monitorMode: RemoteFullscreenMonitorMode;
  monitorName?: string;
};

/** Enumerate physical displays for the full-screen monitor picker. */
export async function listDisplayMonitors(): Promise<DisplayMonitor[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invokeCommand("list_display_monitors");
}

/** Open (or focus) the detached full-screen window for a live RDP/VNC Session. */
export async function openRemoteFullscreen(
  params: OpenRemoteFullscreenParams,
): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invokeCommand("open_remote_fullscreen_window", { request: params });
}

/** Close the detached full-screen window for a Session; the Session keeps running. */
export async function closeRemoteFullscreen(sessionId: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invokeCommand("close_remote_fullscreen_window", { sessionId });
}

/** Close the window this code is running in (used by the detached full-screen host). */
export async function closeCurrentWindow(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await getCurrentWindow().close();
}

/**
 * Re-place the current window over the given physical rectangle. `native`
 * requests true OS full screen (single monitor); span mode passes `native:false`
 * and stays borderless across the virtual desktop.
 */
export async function setCurrentWindowBounds(bounds: {
  x: number;
  y: number;
  width: number;
  height: number;
  native: boolean;
}): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  const { PhysicalPosition, PhysicalSize } = await import("@tauri-apps/api/dpi");
  const win = getCurrentWindow();
  await win.setFullscreen(false);
  await win.setPosition(new PhysicalPosition(bounds.x, bounds.y));
  await win.setSize(new PhysicalSize(Math.max(1, bounds.width), Math.max(1, bounds.height)));
  if (bounds.native) {
    await win.setFullscreen(true);
  }
}

export function logUiDebug(event: string, payload: Record<string, unknown>) {
  if (!isTauriRuntime()) {
    return;
  }
  void invokeCommand("ui_debug_log", { event, payload }).catch(() => undefined);
}

export function logUrlConnectionDebug(event: string, payload: Record<string, unknown>) {
  if (!isTauriRuntime()) {
    return;
  }
  void invokeCommand("url_connection_debug_log", { event, payload }).catch(() => undefined);
}

export async function focusCurrentWebview() {
  if (!isTauriRuntime()) {
    return;
  }
  await getCurrentWebview().setFocus();
}

// Window-level native focus for ordinary app chrome flows.
export async function focusMainWindow() {
  if (!isTauriRuntime()) {
    return;
  }
  await invokeCommand("focus_main_window");
}

export async function listenMainWindowResized(handler: () => void) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }
  return getCurrentWindow().onResized(handler);
}

export async function listenMainWindowFocusChanged(handler: (focused: boolean) => void) {
  if (!isTauriRuntime()) {
    return () => undefined;
  }
  return getCurrentWindow().onFocusChanged((event) => handler(event.payload));
}

export interface WidgetFilePickFilter {
  name: string;
  extensions: string[];
}

export interface WidgetReadFileResult {
  name: string;
  bytes: Uint8Array;
  path: string;
}

/**
 * Open a native file picker and return the selected file's bytes. Used by
 * dashboard script widgets via KK.readLocalFile. Returns null when the user
 * cancels.
 */
export async function pickAndReadFile(
  filters?: WidgetFilePickFilter[],
): Promise<WidgetReadFileResult | null> {
  if (!isTauriRuntime()) {
    throw new Error("File picker is only available in the Tauri runtime.");
  }
  const selection = await openDialog({
    directory: false,
    multiple: false,
    filters: filters && filters.length > 0 ? filters : undefined,
  });
  const path = typeof selection === "string" ? selection : null;
  if (!path) return null;
  const bytes = await readFile(path);
  const name = path.split(/[/\\]/).pop() ?? path;
  return { name, bytes, path };
}

/**
 * Show a native save dialog and write the supplied bytes to the chosen path.
 * Used by dashboard script widgets via KK.saveFile. Returns the chosen path
 * or null if the user cancels.
 */
export async function pickAndSaveFile(
  defaultFilename: string,
  bytes: Uint8Array,
  filters?: WidgetFilePickFilter[],
): Promise<string | null> {
  if (!isTauriRuntime()) {
    throw new Error("Save dialog is only available in the Tauri runtime.");
  }
  const path = await saveDialog({
    defaultPath: defaultFilename,
    filters: filters && filters.length > 0 ? filters : undefined,
  });
  if (typeof path !== "string" || !path) return null;
  await writeFile(path, bytes);
  return path;
}

/**
 * Show a native save dialog for a Markdown file and write the text to the
 * chosen path. Returns the chosen path, or null when the user cancels.
 */
export async function saveMarkdownFile(
  defaultFilename: string,
  contents: string,
  options: { title: string; filterName: string },
): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const path = await saveDialog({
    defaultPath: defaultFilename,
    filters: [{ name: options.filterName, extensions: ["md"] }],
    title: options.title,
  });
  if (typeof path !== "string" || !path) return null;
  await writeTextFile(path, contents);
  return path;
}

export async function selectPngSavePath(defaultFilename: string, title: string) {
  if (!isTauriRuntime()) {
    return null;
  }
  const path = await saveDialog({
    defaultPath: defaultFilename,
    filters: [{ name: "PNG", extensions: ["png"] }],
    title,
  });
  return typeof path === "string" && path ? path : null;
}

export async function selectScreenshotSavePath(defaultPath: string, title: string) {
  if (!isTauriRuntime()) {
    return null;
  }
  const path = await saveDialog({
    defaultPath,
    filters: [
      { name: i18next.t("settings.screenshotsFormatPng"), extensions: ["png"] },
      { name: i18next.t("settings.screenshotsFormatJpeg"), extensions: ["jpg", "jpeg"] },
    ],
    title,
  });
  return typeof path === "string" && path ? path : null;
}

export async function writeDataUrlFile(path: string, dataUrl: string) {
  const encoded = dataUrl.split(",", 2)[1];
  if (!encoded || !dataUrl.startsWith("data:")) {
    throw new Error("The generated file data is invalid.");
  }
  const binary = window.atob(encoded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  await writeFile(path, bytes);
}

export async function selectScreenshotFolder(options: {
  defaultPath?: string;
  title: string;
}) {
  return selectPersistentPath({ ...options, directory: true });
}

export async function selectAutoBackupFolder(options: {
  defaultPath?: string;
  title: string;
}) {
  return selectPersistentPath({ ...options, directory: true });
}

export async function selectUrlDownloadFolder(options: {
  defaultPath?: string;
  title: string;
}) {
  if (!isTauriRuntime()) {
    return null;
  }
  if (await isMacAppStoreBuild()) {
    const paths = await invokeCommand("app_store_file_access", { request: {
      action: "select", title: options.title, directory: true,
      path: options.defaultPath,
    } });
    return paths[0] ?? null;
  }
  const selectedPath = await openDialog({
    defaultPath: options.defaultPath,
    directory: true,
    multiple: false,
    title: options.title,
  });
  return typeof selectedPath === "string" ? selectedPath : null;
}

export async function openFilesystemPath(path: string) {
  if (!isTauriRuntime()) {
    return;
  }
  await invokeCommand("open_filesystem_path", { path });
}

export async function openExternalUrl(url: string) {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(url);
}

let macAppStoreBuildPromise: Promise<boolean> | undefined;
export function isMacAppStoreBuild(): Promise<boolean> {
  if (!isTauriRuntime() || !isMacPlatform()) return Promise.resolve(false);
  return macAppStoreBuildPromise ??= invokeCommand("get_app_mode", undefined)
    .then((mode) => mode.macAppStoreBuild === true)
    .catch((error: unknown) => { macAppStoreBuildPromise = undefined; throw error; });
}

export async function authorizeAppStorePath(path: string, directory?: boolean): Promise<string | null> {
  if (!await isMacAppStoreBuild()) return path;
  const paths = await invokeCommand("app_store_file_access", { request: {
    action: "authorize", path, directory, title: i18next.t("appLauncher.grantAccess"),
  } });
  return paths[0] ?? null;
}
