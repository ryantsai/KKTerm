import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { AssistantPanel } from "./ai/AssistantPanel";
import type { AssistantPageContext } from "./ai/AssistantPanel";
import { ActivityRail } from "./app/ActivityRail";
import type { ActivePage } from "./app/ActivityRail";
import {
  baseModulePageForPersistence,
  loadStoredCustomModuleKey,
  loadStoredActivePage,
  persistActiveCustomModuleKey,
  persistActivePage,
  shouldExpandConnectionPanelOnLaunch,
  type BaseModulePage,
} from "./app/appNavigationPersistence";
import { AppUpdatePrompt } from "./app/AppUpdatePrompt";
import { PortableOnboardingDialog } from "./app/PortableOnboardingDialog";
import { StoreLicensePrompt } from "./app/StoreLicensePrompt";
import { useLaunchPathBridge } from "./app/launchPathBridge";
import { useStartupConnections } from "./app/startupConnections";
import { pushSystemFileMenu } from "./app/systemFileMenu";
import { TitleBar } from "./app/TitleBar";
import {
  findTutorialTargetElement,
  TutorialOverlay,
  type TutorialHighlightRequest,
} from "./app/TutorialOverlay";
import {
  useAppliedColorScheme,
  useAppShellAppearance,
  useDebugFrontendHeartbeat,
  useFrontendLaunchTimestamp,
  useGlobalContextMenuSuppression,
  useHostUsagePolling,
} from "./app/appShellEffects";
import {
  PanelResizeHandle,
  useWorkspaceChromeLayout,
} from "./app/workspaceChromeLayout";
import { ConnectionSidebar } from "./modules/workspace/connections/ConnectionSidebar";
import { useDashboardStore } from "./modules/dashboard/state/dashboardStore";
import { useDashboardBackendInvalidation } from "./modules/dashboard/state/invalidation";
import { useItOpsBackendInvalidation } from "./modules/itops/invalidation";
import { useScreenshotCaptureBridge } from "./modules/screenshots/captureBridge";
import { useScreenshotsStore } from "./modules/screenshots/state";
import { useItOpsStore } from "./modules/itops/state";
import { NoteEditorSheet } from "./modules/notes/NoteEditorSheet";
import { useNoteBindings } from "./modules/notes/noteBindings";
import {
  loadSiteTreeCollapsed,
  saveSiteTreeCollapsed,
} from "./modules/itops/siteTreeState";
import {
  tutorialSurfaceKindForTarget,
  type SystemCleanerNavigationSection,
  type TutorialSurfaceKind,
} from "./app/tutorialNavigationModel";
import { ariaHidden } from "./lib/aria";
import { isImeEditableTarget, useImeCompositionGuard } from "./lib/ime";
import { currentPlatform, isWindowsPlatform, supportsInstallerHelper } from "./lib/platform";
import { useBootstrapSettings } from "./lib/settings";
import {
  CREDENTIAL_UNLOCK_REQUIRED_EVENT,
  invokeCommand,
  isTauriRuntime,
} from "./lib/tauri";
import type { CredentialUnlockRequestDetail } from "./lib/credentialUnlock";
import {
  PORTABLE_IMPORT_REQUEST_KEY,
  PORTABLE_ONBOARDING_COMPLETED_KEY,
} from "./lib/portableMode";
import { EncryptedSecretStoreDialog } from "./modules/settings/EncryptedSecretStoreDialog";
import type { SettingsAssistantContext } from "./modules/settings/settingsAssistantContext";
import type { SettingsSectionId } from "./modules/settings/settingsAssistantContext";
import { useWorkspaceStore } from "./store";
import type { WorkspaceTab } from "./types";
import { StatusBar } from "./modules/workspace/StatusBar";
import { TerminalAttentionLifecycle } from "./modules/workspace/TerminalAttention";
import { TabStrip, WorkspaceCanvas } from "./modules/workspace/WorkspaceCanvas";
import { CustomModuleHost } from "./modules/custom-modules/CustomModuleHost";
import { CustomModuleSecretPrompt } from "./modules/custom-modules/CustomModuleSecretPrompt";
import { VideoRecordingDock } from "./modules/screenshots/VideoRecordingDock";
import type {
  CustomModuleDestination,
  InstalledCustomModule,
} from "./modules/custom-modules/types";
import {
  customModuleDestinationKey,
  customModuleDestinations as deriveCustomModuleDestinations,
  useCustomModules,
} from "./modules/custom-modules/useCustomModules";
import "@xterm/xterm/css/xterm.css";

const DashboardPage = lazy(() =>
  import("./modules/dashboard/DashboardPage").then(({ DashboardPage }) => ({
    default: DashboardPage,
  })),
);
const InstallerPage = lazy(() =>
  import("./modules/installer/InstallerPage").then(({ InstallerPage }) => ({
    default: InstallerPage,
  })),
);
const ItOpsPage = lazy(() =>
  import("./modules/itops/ItOpsPage").then(({ ItOpsPage }) => ({
    default: ItOpsPage,
  })),
);
const ScreenshotsPage = lazy(() =>
  import("./modules/screenshots/ScreenshotsPage").then(({ ScreenshotsPage }) => ({
    default: ScreenshotsPage,
  })),
);
const SystemCleanerPage = lazy(() =>
  import("./modules/system-cleaner/SystemCleanerPage").then(({ SystemCleanerPage }) => ({
    default: SystemCleanerPage,
  })),
);
const SettingsPage = lazy(() =>
  import("./modules/settings/SettingsPage").then(({ SettingsPage }) => ({
    default: SettingsPage,
  })),
);

function App() {
  const { t } = useTranslation();
  const imeGuard = useImeCompositionGuard();
  const launchPageRef = useRef<BaseModulePage | null>(null);
  if (launchPageRef.current === null) {
    const storedPage = loadStoredActivePage();
    launchPageRef.current =
      storedPage === "installer" && !supportsInstallerHelper() ? "workspace" : storedPage;
    if (
      launchPageRef.current === "systemCleaner" &&
      !isWindowsPlatform()
    ) {
      launchPageRef.current = "workspace";
    }
  }
  const [activePage, setActivePage] = useState<ActivePage>(launchPageRef.current);
  const [activeCustomModule, setActiveCustomModule] =
    useState<CustomModuleDestination | null>(null);
  const { modules: installedCustomModules, loaded: customModulesLoaded } = useCustomModules();
  const customModuleDestinations = useMemo(
    () => deriveCustomModuleDestinations(installedCustomModules),
    [installedCustomModules],
  );
  const [dashboardMounted, setDashboardMounted] = useState(
    () => activePage === "dashboard",
  );
  const [installerMounted, setInstallerMounted] = useState(
    () => activePage === "installer",
  );
  const [itopsMounted, setItopsMounted] = useState(() => activePage === "itops");
  const [screenshotsMounted, setScreenshotsMounted] = useState(
    () => activePage === "screenshots",
  );
  const [systemCleanerMounted, setSystemCleanerMounted] = useState(
    () => activePage === "systemCleaner",
  );
  const [activeSettingsSectionId, setActiveSettingsSectionId] =
    useState<SettingsSectionId>("general-settings");
  const previousBasePageRef = useRef<BaseModulePage>(launchPageRef.current);
  const [credentialUnlockDialogOpen, setCredentialUnlockDialogOpen] = useState(false);
  const [credentialUnlockLaunchPrompt, setCredentialUnlockLaunchPrompt] = useState(false);
  const [portableOnboardingOpen, setPortableOnboardingOpen] = useState(false);
  const [credentialUnlockStoreExists, setCredentialUnlockStoreExists] =
    useState<boolean | undefined>(undefined);
  const [credentialUnlockBusy, setCredentialUnlockBusy] = useState(false);
  const [credentialUnlockError, setCredentialUnlockError] = useState<string | null>(null);
  const credentialUnlockCompletionsRef = useRef<Array<(unlocked: boolean) => void>>([]);

  function isOverlayPage(page: ActivePage): page is "settings" {
    return page === "settings";
  }

  const noteEditor = useWorkspaceStore((state) => state.noteEditor);
  const closeNoteEditor = useWorkspaceStore((state) => state.closeNoteEditor);
  const setNoteBound = useNoteBindings((state) => state.setBound);
  const loadNoteBindings = useNoteBindings((state) => state.load);

  // Which Connections own a note is read at startup and whenever the durable
  // Connection tree changes (including selective import and deletion), so
  // every pane toolbar stays in sync without loading note bodies itself.
  useEffect(() => {
    const refresh = () => {
      void loadNoteBindings();
    };
    window.addEventListener("kkterm:connection-tree-invalidated", refresh);
    void loadNoteBindings();
    return () => {
      window.removeEventListener("kkterm:connection-tree-invalidated", refresh);
    };
  }, [loadNoteBindings]);

  const navigateToPage = useCallback((page: ActivePage) => {
    if (page === "installer" && !supportsInstallerHelper()) {
      page = "workspace";
    }
    if (page === "systemCleaner" && !isWindowsPlatform()) {
      page = "workspace";
    }
    const currentBasePage: BaseModulePage = isOverlayPage(activePage)
      ? previousBasePageRef.current
      : activePage;
    const basePage = baseModulePageForPersistence(
      page,
      currentBasePage,
    );
    if (page === "dashboard") {
      setDashboardMounted(true);
    }
    if (page === "installer") {
      setInstallerMounted(true);
    }
    if (page === "itops") {
      setItopsMounted(true);
    }
    if (page === "screenshots") {
      setScreenshotsMounted(true);
    }
    if (page === "systemCleaner") {
      setSystemCleanerMounted(true);
    }
    if (isOverlayPage(page) && !isOverlayPage(activePage)) {
      previousBasePageRef.current = activePage;
    }
    persistActivePage(basePage);
    setActivePage(page);
  }, [activePage]);

  const navigateToCustomModule = useCallback((destination: CustomModuleDestination) => {
    if (activePage !== "settings") {
      previousBasePageRef.current = "customModule";
    }
    setActiveCustomModule(destination);
    persistActiveCustomModuleKey(customModuleDestinationKey(destination));
    persistActivePage("customModule");
    setActivePage("customModule");
  }, [activePage]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlisten = listen("custom-module-open-ai-settings", () => {
      setActiveSettingsSectionId("assistant-settings");
      navigateToPage("settings");
    });
    return () => {
      void unlisten.then((dispose) => dispose());
    };
  }, [navigateToPage]);

  function openAssistantPanel() {
    expandAiPanel();
  }

  function openDashboardView(viewId: string) {
    useDashboardStore.getState().setActiveView(viewId);
    navigateToPage("dashboard");
  }

  function openDashboardPage(viewId?: string) {
    if (viewId) {
      useDashboardStore.getState().setActiveView(viewId);
    }
    navigateToPage("dashboard");
  }

  function navigateForTutorial(request: TutorialHighlightRequest) {
    const navigation = request.navigation;
    if (!navigation) {
      return;
    }
    if (navigation.settingsSectionId) {
      setActiveSettingsSectionId(navigation.settingsSectionId);
    }
    if (navigation.page === "itops" && (navigation.itopsSiteId || navigation.itopsDestination)) {
      useItOpsStore.getState().requestNavigation({
        siteId: navigation.itopsSiteId,
        destination: navigation.itopsDestination,
      });
    }
    if (navigation.page === "systemCleaner" && navigation.systemCleanerSection) {
      setSystemCleanerTutorialNavigation({
        section: navigation.systemCleanerSection,
        requestId: Date.now(),
      });
    }
    navigateToPage(navigation.page);
  }

  // A tutorial target inside a Tab surface (terminal/SFTP/webview/remote desktop)
  // is only in the DOM when a Tab of that kind is active. Activate a matching
  // open Tab if needed; return false when no such Tab is open so the assistant
  // can say so instead of highlighting a control that isn't there.
  function activateWorkspaceTabForSurface(surfaceKind: TutorialSurfaceKind) {
    const store = useWorkspaceStore.getState();
    const matchesSurface = (kind: WorkspaceTab["kind"]) =>
      surfaceKind === "sftp" ? kind === "sftp" || kind === "ftp" : kind === surfaceKind;
    const active = store.tabs.find((tab) => tab.id === store.activeTabId);
    if (active && matchesSurface(active.kind)) {
      return true;
    }
    const match = store.tabs.find((tab) => matchesSurface(tab.kind));
    if (!match) {
      return false;
    }
    store.activateTab(match.id);
    return true;
  }

  const [dashboardAssistantContext, setDashboardAssistantContext] =
    useState<AssistantPageContext>();
  const [itOpsAssistantContext, setItOpsAssistantContext] =
    useState<AssistantPageContext>();
  const [itOpsSiteTreeCollapsed, setItOpsSiteTreeCollapsed] =
    useState(loadSiteTreeCollapsed);
  const [settingsAssistantContext, setSettingsAssistantContext] =
    useState<SettingsAssistantContext>();
  const [tutorialHighlightRequest, setTutorialHighlightRequest] =
    useState<TutorialHighlightRequest>();
  const [systemCleanerTutorialNavigation, setSystemCleanerTutorialNavigation] =
    useState<{ section: SystemCleanerNavigationSection; requestId: number }>();
  const appearanceSettings = useWorkspaceStore((state) => state.appearanceSettings);
  const appliedColorScheme = useAppliedColorScheme(appearanceSettings.colorScheme);
  const hideTopTabButtons = useWorkspaceStore((state) => state.generalSettings.hideTopTabButtons);
  const statusBarEnabled = useWorkspaceStore((state) => state.generalSettings.statusBarEnabled);
  const showItOps = useWorkspaceStore((state) => state.generalSettings.showItOps);
  const showScreenshotsOnRail = useWorkspaceStore(
    (state) => state.generalSettings.showScreenshotsOnRail,
  );
  const showSystemCleanerOnRail = useWorkspaceStore(
    (state) => state.generalSettings.showSystemCleanerOnRail,
  );
  const screenshotEditorRequestId = useScreenshotsStore((state) => state.editorRequestId);
  const resetAllLayouts = useWorkspaceStore((state) => state.resetAllLayouts);
  const appShellRef = useRef<HTMLDivElement | null>(null);
  const {
    aiPanelLayout,
    aiPanelAnimating,
    connectionPanelLayout,
    connectionPanelAnimating,
    expandConnectionPanel,
    expandAiPanel,
    handleAiPanelResize,
    handleConnectionPanelResize,
    panelAnimating,
    resetWorkspaceChromeLayout,
    toggleAiPanel,
    toggleConnectionPanel,
  } = useWorkspaceChromeLayout(
    resetAllLayouts,
    appShellRef,
    shouldExpandConnectionPanelOnLaunch(launchPageRef.current),
  );

  const { appModeReady, credentialSettingsReady, generalSettingsReady } = useBootstrapSettings();
  const appModeInfo = useWorkspaceStore((state) => state.appModeInfo);
  useDashboardBackendInvalidation();
  useItOpsBackendInvalidation();
  useScreenshotCaptureBridge();
  useLaunchPathBridge({
    openScreenshots: () => navigateToPage("screenshots"),
    openWorkspace: () => navigateToPage("workspace"),
  });
  useStartupConnections(generalSettingsReady);

  useEffect(() => {
    void pushSystemFileMenu({
      fileMenu: t("app.fileMenu"),
      open: t("app.openFile"),
    });
  }, [t]);

  useEffect(() => {
    if (!screenshotEditorRequestId) {
      return;
    }
    navigateToPage("screenshots");
    if (isTauriRuntime()) {
      const mainWindow = getCurrentWindow();
      void mainWindow.show()
        .then(() => mainWindow.unminimize())
        .then(() => mainWindow.setFocus())
        .catch((error) => {
          useWorkspaceStore.getState().showStatusBarNotice(
            error instanceof Error ? error.message : String(error),
            { tone: "error" },
          );
        });
    }
  }, [navigateToPage, screenshotEditorRequestId]);
  useDebugFrontendHeartbeat();
  useFrontendLaunchTimestamp();
  useHostUsagePolling();
  useGlobalContextMenuSuppression();
  useAppShellAppearance({
    aiPanelLayout,
    aiPanelAnimating,
    appliedColorScheme,
    appShellRef,
    appearanceSettings,
    connectionPanelLayout,
    connectionPanelAnimating,
  });

  useEffect(() => {
    if (!appModeReady || !credentialSettingsReady || appModeInfo.mode !== "portable") {
      return;
    }
    try {
      setPortableOnboardingOpen(
        window.localStorage.getItem(PORTABLE_ONBOARDING_COMPLETED_KEY) !== "1",
      );
    } catch {
      setPortableOnboardingOpen(true);
    }
  }, [appModeInfo.mode, appModeReady, credentialSettingsReady]);

  function completePortableOnboarding() {
    try {
      window.localStorage.setItem(PORTABLE_ONBOARDING_COMPLETED_KEY, "1");
    } catch {
      // The dialog can still be dismissed for this launch.
    }
    setPortableOnboardingOpen(false);
  }

  function openPortableImport() {
    completePortableOnboarding();
    try {
      window.sessionStorage.setItem(PORTABLE_IMPORT_REQUEST_KEY, "1");
    } catch {
      // General Settings still exposes Import if session storage is unavailable.
    }
    setActiveSettingsSectionId("general-settings");
    navigateToPage("settings");
  }

  function openPortableEncryptedStorageSetup() {
    completePortableOnboarding();
    setCredentialUnlockError(null);
    setCredentialUnlockLaunchPrompt(true);
    void invokeCommand("credential_secret_store_status", undefined)
      .then((status) => {
        setCredentialUnlockStoreExists(status.encryptedStoreExists);
        setCredentialUnlockDialogOpen(true);
      })
      .catch(() => {
        setCredentialUnlockStoreExists(undefined);
        setCredentialUnlockDialogOpen(true);
      });
  }

  useEffect(() => {
    const credentialUnlockCompletions = credentialUnlockCompletionsRef.current;

    function openCredentialUnlockPrompt(event: Event) {
      const completion = (event as CustomEvent<CredentialUnlockRequestDetail>).detail?.complete;
      if (completion) {
        credentialUnlockCompletions.push(completion);
      }
      setCredentialUnlockError(null);
      setCredentialUnlockDialogOpen(true);
      void invokeCommand("credential_secret_store_status", undefined)
        .then((status) => setCredentialUnlockStoreExists(status.encryptedStoreExists))
        .catch(() => setCredentialUnlockStoreExists(undefined));
    }

    window.addEventListener(CREDENTIAL_UNLOCK_REQUIRED_EVENT, openCredentialUnlockPrompt);
    return () => {
      window.removeEventListener(CREDENTIAL_UNLOCK_REQUIRED_EVENT, openCredentialUnlockPrompt);
      for (const complete of credentialUnlockCompletions.splice(0)) {
        complete(false);
      }
    };
  }, []);

  function completeCredentialUnlockRequests(unlocked: boolean) {
    for (const complete of credentialUnlockCompletionsRef.current.splice(0)) {
      complete(unlocked);
    }
  }

  async function configureCredentialUnlockStore(request: {
    password: string;
    createIfMissing: boolean;
    resetExisting?: boolean;
  }) {
    try {
      setCredentialUnlockBusy(true);
      setCredentialUnlockError(null);
      await invokeCommand("configure_encrypted_file_secret_store", { request });
      setCredentialUnlockDialogOpen(false);
      setCredentialUnlockLaunchPrompt(false);
      setCredentialUnlockStoreExists(true);
      window.dispatchEvent(new CustomEvent("kkterm:credential-store-status-changed"));
      completeCredentialUnlockRequests(true);
    } catch (error) {
      setCredentialUnlockError(error instanceof Error ? error.message : String(error));
    } finally {
      setCredentialUnlockBusy(false);
    }
  }

  function assistantPageContext() {
    if (activePage === "dashboard") {
      return dashboardAssistantContext;
    }
    if (activePage === "settings") {
      return settingsAssistantContext;
    }
    if (activePage === "itops") {
      return itOpsAssistantContext;
    }
    if (activePage === "customModule" && activeCustomModule) {
      return customModuleAssistantContext(
        activeCustomModule,
        installedCustomModules,
        t,
      );
    }
    return undefined;
  }

  function customModuleAssistantContext(
    destination: CustomModuleDestination,
    installedModules: InstalledCustomModule[],
    t: (key: string) => string,
  ) {
    const installed = installedModules.find(
      (module) => module.id === destination.moduleId,
    );
    if (!installed) {
      return undefined;
    }
    const contribution = installed.modules.find(
      (entry) => entry.id === destination.contributionId,
    );
    const permissions = installed.permissions;
    const granted = [
      permissions.storage ? "storage" : null,
      permissions.documentStorage ? "documentStorage" : null,
      permissions.blobStorage ? "blobStorage" : null,
      permissions.browserStorage ? "browserStorage" : null,
      permissions.openExternal ? "openExternal" : null,
      permissions.clipboard ? "clipboard" : null,
      permissions.secretReferences ? "secretReferences" : null,
      permissions.hostUi ? "hostUi" : null,
      permissions.hostAi ? "hostAi" : null,
      permissions.files
        ? `files(open:${permissions.files.open}, save:${permissions.files.save}, directoryRead:${permissions.files.directoryRead}, directoryWrite:${permissions.files.directoryWrite}, extensions:${permissions.files.extensions.join(",") || "none"})`
        : null,
      permissions.networkFetch
        ? `networkFetch(origins:${permissions.networkFetch.origins.join(",") || "none"}, allowPrivateNetwork:${permissions.networkFetch.allowPrivateNetwork})`
        : null,
      permissions.hostIntegration
        ? `hostIntegration(openPath:${permissions.hostIntegration.openPath}, revealPath:${permissions.hostIntegration.revealPath}, share:${permissions.hostIntegration.share}, print:${permissions.hostIntegration.print})`
        : null,
    ].filter((entry): entry is string => entry !== null);
    return {
      contextKind: "customModule" as const,
      contextLabel: `${installed.name} - ${contribution?.title ?? destination.title}`,
      connectionLabel: t("ai.customModuleContextLabel"),
      sourceLabel: destination.title,
      text: [
        t("ai.customModuleContextIntro"),
        "KKTerm Custom Modules are isolated third-party WebView apps installed by the user; they run locally inside their own restricted WebView without a bundled server.",
        "The user is viewing this module; answer questions about it using the metadata below. You cannot modify the module, read its internal state, or run tools inside it — the module owns its own interface. Only describe capabilities the module actually declares; do not invent permissions it does not have.",
        granted.length > 0
          ? `Granted permissions: ${granted.join(", ")}`
          : "Granted permissions: none",
        `Module metadata:\n${JSON.stringify(
          {
            name: installed.name,
            version: installed.version,
            publisher: installed.publisher,
            summary: installed.summary,
            apiVersion: installed.apiVersion,
            source: installed.source,
            trust: installed.trust,
            enabled: installed.enabled,
            health: installed.health,
            contribution: contribution
              ? {
                  id: contribution.id,
                  title: contribution.title,
                  entrypoint: contribution.entrypoint,
                  routing: contribution.routing,
                }
              : { id: destination.contributionId, title: destination.title },
          },
          null,
          2,
        )}`,
      ].join("\n"),
    };
  }

  function shouldRevealConnectionPanelForTutorial(targetId: string) {
    return targetId.trim().startsWith("connections.");
  }

  function shouldRevealItOpsSiteTreeForTutorial(targetId: string) {
    return targetId.trim() === "itops.sitesTree";
  }

  function shouldRevealAiPanelForTutorial(targetId: string) {
    return targetId.trim().startsWith("assistant.");
  }

  async function handleTutorialRequest(request: TutorialHighlightRequest) {
    navigateForTutorial(request);
    if (shouldRevealConnectionPanelForTutorial(request.targetId)) {
      expandConnectionPanel();
    }
    if (shouldRevealItOpsSiteTreeForTutorial(request.targetId)) {
      setItOpsSiteTreeCollapsed(false);
    }
    if (shouldRevealAiPanelForTutorial(request.targetId)) {
      expandAiPanel();
    }
    const surfaceKind = tutorialSurfaceKindForTarget(request.targetId);
    if (surfaceKind && !activateWorkspaceTabForSurface(surfaceKind)) {
      return { ok: false, error: t("ai.tutorialSurfaceNotOpen") };
    }
    const target = await waitForTutorialTarget(request.targetId);
    if (!target) {
      return { ok: false, error: t("ai.tutorialTargetNotFound") };
    }
    setTutorialHighlightRequest(request);
    return { ok: true };
  }

  // The IT Ops Module shows by default, but users can hide it. If it gets
  // turned off while it is the active (or last-active) page, fall back to the
  // Workspace so the user is never stranded on a Module they can't navigate to.
  useEffect(() => {
    if (showItOps) {
      return;
    }
    if (previousBasePageRef.current === "itops") {
      previousBasePageRef.current = "workspace";
    }
    if (activePage === "itops") {
      persistActivePage("workspace");
      setActivePage("workspace");
    }
  }, [showItOps, activePage]);

  // Same stranding guard as IT Ops: hiding the Screenshots Module while it is
  // the active (or last-active) page falls back to the Workspace.
  useEffect(() => {
    if (showScreenshotsOnRail) {
      return;
    }
    if (previousBasePageRef.current === "screenshots") {
      previousBasePageRef.current = "workspace";
    }
    if (activePage === "screenshots") {
      persistActivePage("workspace");
      setActivePage("workspace");
    }
  }, [showScreenshotsOnRail, activePage]);

  // Same stranding guard as Screenshots: hiding the System Cleaner Module
  // while it is the active (or last-active) page falls back to the Workspace.
  useEffect(() => {
    if (showSystemCleanerOnRail) {
      return;
    }
    if (previousBasePageRef.current === "systemCleaner") {
      previousBasePageRef.current = "workspace";
    }
    if (activePage === "systemCleaner") {
      persistActivePage("workspace");
      setActivePage("workspace");
    }
  }, [showSystemCleanerOnRail, activePage]);

  useEffect(() => {
    if (!customModulesLoaded) return;
    if (!activeCustomModule) {
      if (activePage !== "customModule" && previousBasePageRef.current !== "customModule") return;
      const storedKey = loadStoredCustomModuleKey();
      const restored = customModuleDestinations.find(
        (destination) => customModuleDestinationKey(destination) === storedKey,
      );
      if (restored) {
        setActiveCustomModule(restored);
        return;
      }
      persistActiveCustomModuleKey(null);
      if (previousBasePageRef.current === "customModule") {
        previousBasePageRef.current = "workspace";
      }
      if (activePage === "customModule") {
        persistActivePage("workspace");
        setActivePage("workspace");
      }
      return;
    }
    const activeKey = customModuleDestinationKey(activeCustomModule);
    if (customModuleDestinations.some((destination) => customModuleDestinationKey(destination) === activeKey)) {
      return;
    }
    setActiveCustomModule(null);
    persistActiveCustomModuleKey(null);
    if (previousBasePageRef.current === "customModule") {
      previousBasePageRef.current = "workspace";
    }
    if (activePage === "customModule") {
      persistActivePage("workspace");
      setActivePage("workspace");
    }
  }, [activeCustomModule, activePage, customModuleDestinations, customModulesLoaded]);

  useEffect(() => {
    saveSiteTreeCollapsed(itOpsSiteTreeCollapsed);
  }, [itOpsSiteTreeCollapsed]);

  const visibleBasePage = isOverlayPage(activePage)
    ? previousBasePageRef.current
    : activePage;

  return (
    <div
      className="app-root"
      data-platform={currentPlatform()}
      data-color-scheme={appliedColorScheme}
      data-selected-color-scheme={appearanceSettings.colorScheme}
      // Portaled dialogs still bubble through this React tree, so keep the
      // IME action boundary here instead of relying on individual editors.
      onCompositionEndCapture={imeGuard.onCompositionEnd}
      onCompositionStartCapture={imeGuard.onCompositionStart}
      onKeyDownCapture={(event) => {
        if (!isImeEditableTarget(event.target)) {
          return;
        }
        if (imeGuard.shouldSuppressAction(event.nativeEvent)) {
          event.stopPropagation();
        }
      }}
      onSubmitCapture={(event) => {
        if (imeGuard.consumeSuppressedSubmit()) {
          event.preventDefault();
          event.stopPropagation();
        }
      }}
    >
      <TitleBar
        activePage={activePage}
        aiPanelCollapsed={aiPanelLayout.collapsed}
        connectionPanelCollapsed={connectionPanelLayout.collapsed}
        itOpsSiteTreeCollapsed={itOpsSiteTreeCollapsed}
        showWorkspaceOpenMenu={hideTopTabButtons}
        onToggleAiPanel={toggleAiPanel}
        onToggleConnectionPanel={toggleConnectionPanel}
        onToggleItOpsSiteTree={() =>
          setItOpsSiteTreeCollapsed((collapsed) => !collapsed)
        }
      />
      <div
        ref={appShellRef}
        className={`app-shell ${panelAnimating ? "panel-animating" : ""} ${
          activePage === "settings" ? "settings-mode" : ""
        } ${
          connectionPanelLayout.collapsed ? "connections-collapsed" : ""
        } ${aiPanelLayout.collapsed ? "ai-assist-collapsed" : ""} ${
          statusBarEnabled ? "" : "status-bar-hidden"
        }`}
      >
      <ActivityRail
        key="activity-rail"
        activePage={activePage}
        connectionsCollapsed={connectionPanelLayout.collapsed}
        onConnectionsToggle={toggleConnectionPanel}
        onNavigate={navigateToPage}
        customModuleDestinations={customModuleDestinations}
        activeCustomModule={activeCustomModule}
        onNavigateCustomModule={navigateToCustomModule}
      />
      <div key="workspace-page" className="workspace-page" {...ariaHidden(visibleBasePage !== "workspace")}>
        <div className="connection-panel-slot">
          <ConnectionSidebar
            onExternalOpenConnection={() => navigateToPage("workspace")}
            onRevealPanel={expandConnectionPanel}
            onTogglePanel={toggleConnectionPanel}
          />
        </div>
        {connectionPanelLayout.collapsed ? (
          <div className="connection-collapsed-separator" aria-hidden="true" />
        ) : (
          <PanelResizeHandle
            ariaLabel={t("app.resizeConnections")}
            dataTutorialId="app.connectionsResize"
            side="left"
            onPointerDown={handleConnectionPanelResize}
          />
        )}
        <main className={`workspace${hideTopTabButtons ? " workspace-tabs-hidden" : ""}`}>
          {hideTopTabButtons ? null : <TabStrip />}
          <WorkspaceCanvas
            onOpenAssistant={openAssistantPanel}
            workspaceActive={visibleBasePage === "workspace"}
          />
        </main>
      </div>
      <PanelResizeHandle
        key="ai-resize-handle"
        ariaLabel={t("app.resizeAiAssistant")}
        dataTutorialId="app.aiAssistantResize"
        side="right"
        collapsed={aiPanelLayout.collapsed}
        collapsedLabel={t("app.aiAssistant")}
        showCollapsedTab={false}
        onClick={aiPanelLayout.collapsed ? expandAiPanel : undefined}
        onPointerDown={handleAiPanelResize}
      />
      <div className="assistant-panel-slot">
        <AssistantPanel
          key="assistant-panel"
          collapsed={aiPanelLayout.collapsed}
          onOpenDashboard={openDashboardPage}
          onOpenSettings={() => navigateToPage("settings")}
          onOpenWorkspace={() => navigateToPage("workspace")}
          onTogglePanel={toggleAiPanel}
          onTutorialRequest={handleTutorialRequest}
          pageContext={assistantPageContext()}
        />
      </div>
      <Suspense fallback={null}>
      {activePage === "settings" ? (
        <SettingsPage
          key="settings-page"
          activeSectionId={activeSettingsSectionId}
          onBack={() => setActivePage(previousBasePageRef.current)}
          onActiveSectionChange={setActiveSettingsSectionId}
          onAssistantContextChange={setSettingsAssistantContext}
          onResetLayout={resetWorkspaceChromeLayout}
        />
      ) : null}
      {dashboardMounted ? (
        <DashboardPage
          key="dashboard-page"
          dashboardActive={visibleBasePage === "dashboard"}
          onAssistantContextChange={setDashboardAssistantContext}
        />
      ) : null}
      {installerMounted ? (
        <InstallerPage key="installer-page" active={visibleBasePage === "installer"} />
      ) : null}
      {itopsMounted ? (
        <ItOpsPage
          key="itops-page"
          active={visibleBasePage === "itops"}
          siteTreeCollapsed={itOpsSiteTreeCollapsed}
          onAssistantContextChange={setItOpsAssistantContext}
          onShowWorkspace={() => navigateToPage("workspace")}
        />
      ) : null}
      {screenshotsMounted ? (
        <ScreenshotsPage
          key="screenshots-page"
          active={visibleBasePage === "screenshots"}
        />
      ) : null}
      {systemCleanerMounted ? (
        <SystemCleanerPage
          key="system-cleaner-page"
          active={visibleBasePage === "systemCleaner"}
          onOpenAssistant={openAssistantPanel}
          tutorialNavigation={systemCleanerTutorialNavigation}
        />
      ) : null}
      <CustomModuleHost
        active={visibleBasePage === "customModule"}
        blockingOverlayOpen={activePage === "settings"}
        destination={activeCustomModule}
      />
      <CustomModuleSecretPrompt />
      </Suspense>
      <VideoRecordingDock />
      {noteEditor ? (
        <NoteEditorSheet
          connectionId={noteEditor.connectionId}
          connectionName={noteEditor.connectionName}
          onBoundChange={setNoteBound}
          onClose={closeNoteEditor}
          showItOps={() => navigateToPage("itops")}
          showWorkspace={() => navigateToPage("workspace")}
        />
      ) : null}
      <TutorialOverlay
        key="tutorial-overlay"
        onDismiss={() => setTutorialHighlightRequest(undefined)}
        request={tutorialHighlightRequest}
      />
      {credentialUnlockDialogOpen ? (
        <EncryptedSecretStoreDialog
          busy={credentialUnlockBusy}
          encryptedStoreExists={credentialUnlockStoreExists}
          error={credentialUnlockError}
          initialMode={credentialUnlockStoreExists === false ? "create" : "unlock"}
          launchPrompt={credentialUnlockLaunchPrompt}
          platform={currentPlatform()}
          onCancel={() => {
            setCredentialUnlockDialogOpen(false);
            setCredentialUnlockLaunchPrompt(false);
            setCredentialUnlockError(null);
            completeCredentialUnlockRequests(false);
          }}
          onSubmit={configureCredentialUnlockStore}
        />
      ) : null}
      {portableOnboardingOpen ? (
        <PortableOnboardingDialog
          dataDir={appModeInfo.dataDir}
          onImport={openPortableImport}
          onLater={completePortableOnboarding}
          onSetupEncryptedStorage={openPortableEncryptedStorageSetup}
        />
      ) : null}
      <TerminalAttentionLifecycle />
      {statusBarEnabled ? (
        <StatusBar
          key="status-bar"
          onOpenAssistant={openAssistantPanel}
          onOpenDashboardView={openDashboardView}
          onOpenWorkspace={() => navigateToPage("workspace")}
          installerActive={visibleBasePage === "installer"}
        />
      ) : null}
      <AppUpdatePrompt
        key="app-update-prompt"
        settingsReady={appModeReady && generalSettingsReady}
      />
      <StoreLicensePrompt
        key="store-license-prompt"
        enabled={appModeReady && appModeInfo.updatesManagedByPlatformStore}
      />
      </div>
    </div>
  );
}

function waitForTutorialTarget(targetId: string) {
  return new Promise<HTMLElement | undefined>((resolve) => {
    let attempts = 0;

    function check() {
      const target = findTutorialTargetElement(targetId);
      if (target || attempts >= 12) {
        resolve(target);
        return;
      }
      attempts += 1;
      window.requestAnimationFrame(check);
    }

    check();
  });
}

export default App;
