<script lang="ts">
  import { onMount } from "svelte";
  import { fade, fly, slide } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { convertFileSrc, isTauri, invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import DOMPurify from "dompurify";
  import { marked } from "marked";
  import Icon from "./lib/Icon.svelte";
  import SkinPreview from "./lib/SkinPreview.svelte";
  import appIcon from "../app-icon.png";

  type Page = "home" | "instances" | "explore" | "locker";
  type ExploreCategory = "modpack" | "mod" | "resourcepack" | "datapack" | "shader";
  type ExploreSort = "relevance" | "downloads" | "follows" | "newest" | "updated";
  type InstanceStorageMode = "shared" | "separate";
  type NotificationBadgeStyle = "count" | "dot";
  type ModrinthProject = {
    project_id: string;
    project_type: string;
    slug: string;
    title: string;
    description: string;
    author: string;
    icon_url: string | null;
    downloads: number;
    follows: number;
    versions: string[];
    categories: string[];
    date_modified: string;
  };
  type ModrinthProjectDetails = ModrinthProject & {
    body?: string;
    gallery?: { url: string; title: string; description: string }[];
    license?: { id: string; name: string };
    source_url?: string | null;
    wiki_url?: string | null;
  };
  type ModrinthProjectVersion = {
    id: string;
    name: string;
    version_number: string;
    version_type: "release" | "beta" | "alpha";
    game_versions: string[];
    loaders: string[];
    date_published: string;
    files: { filename: string; url: string; primary: boolean; size: number }[];
  };
  type InstalledProject = {
    projectId: string;
    title: string;
    projectType: ExploreCategory;
    versionNumber: string;
  };
  type ModrinthInstallResult = {
    path: string;
    filesInstalled: number;
    versionNumber: string;
    minecraftVersion: string;
    loader: string;
  };
  type LauncherInstance = {
    name: string;
    version: string;
    style: string;
    tags: string[];
    lastPlayed: string;
    lastPlayedRank: number;
    worlds: { name: string; lastPlayed: string }[];
    servers: { name: string; address: string; lastPlayed: string }[];
    minecraftVersion?: string;
    loader?: string;
    memoryGb?: number;
    windowWidth?: number;
    windowHeight?: number;
    installedProjects?: InstalledProject[];
  };
  type InstanceRuntime = {
    instanceName: string;
    status: "preparing" | "running" | "stopping" | "stopped" | "crashed" | "error";
    pid: number | null;
    exitCode: number | null;
    logs: string[];
  };
  type LockerOutfit = {
    name: string;
    style: string;
    category: string;
    favorite: boolean;
    tags: string[];
    imagePath?: string;
  };
  type SettingsSection =
    | "appearance"
    | "language"
    | "launcher"
    | "discord"
    | "updates"
    | "game-memory"
    | "game-window"
    | "notifications"
    | "resources"
    | "about";
  type NotificationPosition =
    | "top-left"
    | "top-center"
    | "top-right"
    | "bottom-left"
    | "bottom-center"
    | "bottom-right";
  type NotificationSound = "soft" | "bell" | "digital";
  type ProjectAction = "install" | "create-instance";
  type NotificationKind = "activity" | "message";
  type LauncherNotification = {
    id: number;
    title: string;
    message: string;
    read: boolean;
  };
  type ItemKind = "instance" | "outfit";
  type ItemContextKind = ItemKind | "server";
  type ItemTarget = { kind: ItemKind; name: string };
  type SavedServerReference = { instanceName: string; name: string; address: string };
  type AppearanceKey =
    | "background"
    | "sidebar"
    | "topbar"
    | "outline"
    | "accent"
    | "button"
    | "panel"
    | "input"
    | "text"
    | "disabledText";
  type LauncherSettings = {
    memory: number;
    startMaximized: boolean;
    closeToTray: boolean;
    requireAccount: boolean;
    discordEnabled: boolean;
    hideServerDetails: boolean;
    activitySoundEnabled: boolean;
    messageSoundEnabled: boolean;
    notificationPosition: NotificationPosition;
    notificationSound: NotificationSound;
    notificationVolume: number;
    notificationBadgeStyle: NotificationBadgeStyle;
    instanceStorageMode: InstanceStorageMode;
    zoom: number;
    radius: number;
    appearance: Record<AppearanceKey, string>;
  };
  type LauncherAccount = { username: string; uuid: string; accountType: "offline" | "microsoft" };
  type AccountState = { accounts: LauncherAccount[]; activeAccountUuid: string | null };
  type MicrosoftAuthorizationPrompt = {
    authorizationUrl: string;
    expiresIn: number;
    interval: number;
  };
  type MicrosoftLoginPollResult = {
    status: "pending" | "complete";
    interval: number;
    accountState: AccountState | null;
  };
  type ResourceUsage = {
    totalBytes: number;
    categories: { name: string; sizeBytes: number }[];
  };

  let activePage: Page = "home";
  let pageHistory: Page[] = ["home"];
  let pageHistoryIndex = 0;
  let settingsSection: SettingsSection = "appearance";
  let settingsModalOpen = false;
  let activeColorPicker: AppearanceKey | null = null;
  let colorPickerPosition: { left: number; top: number } | null = null;
  let colorHue = 250;
  let colorSaturation = 0.8;
  let colorValue = 0.8;
  let colorPickerDragging = false;
  let activeInstanceMenu: "tags" | "filters" | null = null;
  let activeLockerMenu: "tags" | "filters" | null = null;
  let exploreCategory: ExploreCategory = "modpack";
  let exploreQuery = "";
  let exploreLoader = "";
  let exploreFacet = "";
  let exploreVersion = "";
  let exploreSort: ExploreSort = "relevance";
  let exploreProjects: ModrinthProject[] = [];
  let compatibleProjectVersions: ModrinthProjectVersion[] = [];
  let exploreTotalHits = 0;
  let exploreOffset = 0;
  let exploreLoading = false;
  let exploreError = "";
  let exploreAbortController: AbortController | null = null;
  let exploreRequestId = 0;
  let exploreDebounceTimer: number | undefined;
  let exploreSelectedProject: ModrinthProjectDetails | null = null;
  let exploreProjectVersions: ModrinthProjectVersion[] = [];
  let projectVersionGameFilter = "";
  let projectVersionTypeFilter = "";
  let projectDetailTab: "description" | "gallery" | "versions" = "description";
  let availableGameVersions: string[] = [];
  let availableMinecraftVersions: string[] = [];
  let availableLoaders: string[] = [];
  let exploreProjectLoading = false;
  let exploreProjectError = "";
  let filteredExploreProjectVersions: ModrinthProjectVersion[] = [];
  let projectAction: ProjectAction | null = null;
  let projectActionProject: ModrinthProjectDetails | null = null;
  let projectActionBusy = false;
  let projectActionError = "";
  let projectActionNotice = "";
  let projectActionCompleted = false;
  let selectedInstanceForProject = "";
  let selectedGameVersion = "";
  let selectedLoader = "";
  let selectedProjectVersionId = "";
  let selectedWorldName = "";
  let newInstanceName = "";
  let instanceQuery = "";
  let instanceTagFilter: string | null = null;
  let instanceSort: "name" | "version" | "recent" = "name";
  let selectedInstanceName = "For PvP";
  let instanceStateLoaded = false;
  let instanceSavePending = false;
  let runtimeByInstance: Record<string, InstanceRuntime> = {};
  let launchPendingName = "";
  let logsInstanceName = "";
  let instanceConfigOpen = false;
  let instanceConfigName = "";
  let instanceConfigMemory = 4;
  let instanceConfigWidth = 854;
  let instanceConfigHeight = 480;
  let groupSelectionMode = false;
  let groupSelectedNames: string[] = [];
  let addServerOpen = false;
  let newServerName = "";
  let newServerAddress = "";
  let serverFormError = "";
  let selectedLockerFile: File | null = null;
  let outfitImportError = "";
  let outfitImportBusy = false;
  let exploreVersionMenuOpen = false;
  let externalLinkUrl = "";
  let externalLinkDialogOpen = false;
  let lockerTagFilter = "";
  let newOutfitName = "";
  let newOutfitTags = "";
  let newOutfitType: "slim" | "classic" = "classic";
  let lockerQuery = "";
  let lockerCategory = "Skins";
  let lockerFavoritesOnly = false;
  let selectedOutfitName = "Vicsoni";
  let appliedOutfitName = "";
  let savedLookNames: string[] = [];
  let notice = "";
  let noticeTimer: number | undefined;
  let settingsError = "";
  let resourceUsage: ResourceUsage | null = null;
  let resourceUsageLoading = false;
  let resourceUsageError = "";
  const defaultSettings: LauncherSettings = {
    memory: 4,
    startMaximized: true,
    closeToTray: false,
    requireAccount: true,
    discordEnabled: false,
    hideServerDetails: false,
    activitySoundEnabled: false,
    messageSoundEnabled: true,
    notificationPosition: "bottom-right",
    notificationSound: "soft",
    notificationVolume: 70,
    notificationBadgeStyle: "count",
    instanceStorageMode: "shared",
    zoom: 100,
    radius: 10,
    appearance: {
      background: "#080914ff",
      sidebar: "#090a17ff",
      topbar: "#090a17ff",
      outline: "#292a47ff",
      accent: "#7145baff",
      button: "#08d54dff",
      panel: "#101124ff",
      input: "#0a0b19ff",
      text: "#f7f7ffff",
      disabledText: "#777895ff",
    },
  };
  let settings: LauncherSettings = structuredClone(defaultSettings);
  let appearanceDrafts: Record<AppearanceKey, string> = { ...defaultSettings.appearance };
  let appearanceStyle = "";
  let accountState: AccountState = { accounts: [], activeAccountUuid: null };
  let activeAccount: LauncherAccount | undefined;
  let accountStateLoaded = false;
  let accountModalOpen = false;
  let accountModalFirstRun = false;
  let accountPendingDeletion: LauncherAccount | null = null;
  let deletingAccount = false;
  let itemContextMenu: { kind: ItemContextKind; name: string; x: number; y: number } | null = null;
  let contextServer: SavedServerReference | null = null;
  let serverEditTarget: { instanceName: string; address: string } | null = null;
  let serverPendingDeletion: SavedServerReference | null = null;
  let serverBusy = false;
  let itemEditor: ItemTarget | null = null;
  let itemPendingDeletion: ItemTarget | null = null;
  let itemNameDraft = "";
  let itemActionError = "";
  let activityExpanded = false;
  let messagesExpanded = false;
  let profileMenuOpen = false;
  let notificationsOpen = false;
  let activityNotifications: LauncherNotification[] = [];
  let messageNotifications: LauncherNotification[] = [];
  let notificationSequence = 0;
  let notificationToastStyle = "";
  let unreadNotificationsCount = 0;
  let unreadMessagesCount = 0;
  let accountBusy = false;
  let accountError = "";
  let accountProvider: "offline" | "microsoft" = "offline";
  let microsoftClientId = "";
  let microsoftLoginPrompt: MicrosoftAuthorizationPrompt | null = null;
  let microsoftLoginBusy = false;
  let microsoftLoginStatus = "";
  let microsoftLoginError = "";
  let microsoftLoginTimer: number | undefined;
  let username = "";
  let usernameErrorVisible = false;
  let usernameValidationError = "";
  let launcherLocked = true;
  let instanceCreatorOpen = false;
  let newStandaloneInstanceName = "";
  let newStandaloneMinecraftVersion = "1.21.11";
  let newStandaloneLoader = "fabric";
  let groupCreatorOpen = false;
  let newGroupName = "";
  let lockerFileInput: HTMLInputElement | undefined;
  let lockerImportOpen = false;
  let startupLoading = true;
  let pointerDownInsideFloatingMenu = false;
  let pointerDownInsideSettings = false;

  $: activeAccount = accountState.accounts.find(
    (account) => account.uuid === accountState.activeAccountUuid,
  );
  $: launcherLocked =
    settings.requireAccount && (!accountStateLoaded || !activeAccount);
  $: usernameValidationError =
    usernameErrorVisible ? validateOfflineUsername(username) : "";
  $: appearanceStyle = [
    `--appearance-background: ${settings.appearance.background}`,
    `--appearance-sidebar: ${settings.appearance.sidebar}`,
    `--appearance-topbar: ${settings.appearance.topbar}`,
    `--appearance-outline: ${settings.appearance.outline}`,
    `--appearance-accent: ${settings.appearance.accent}`,
    `--appearance-button: ${settings.appearance.button}`,
    `--appearance-panel: ${settings.appearance.panel}`,
    `--appearance-input: ${settings.appearance.input}`,
    `--appearance-text: ${settings.appearance.text}`,
    `--appearance-disabled-text: ${settings.appearance.disabledText}`,
    `--launcher-zoom: ${settings.zoom / 100}`,
    `--launcher-width: ${(10000 / settings.zoom).toFixed(4)}vw`,
    `--launcher-height: ${(10000 / settings.zoom).toFixed(4)}dvh`,
    `--control-radius: ${settings.radius}px`,
  ].join("; ");
  $: notificationToastStyle = getNotificationPositionStyle(settings.notificationPosition);
  $: unreadNotificationsCount =
    activityNotifications.filter((item) => !item.read).length +
    messageNotifications.filter((item) => !item.read).length;
  $: unreadMessagesCount = messageNotifications.filter((item) => !item.read).length;
  $: filteredExploreProjectVersions = exploreProjectVersions.filter(
    (version) =>
      (!projectVersionGameFilter || version.game_versions.includes(projectVersionGameFilter)) &&
      (!projectVersionTypeFilter || version.version_type === projectVersionTypeFilter),
  );

  onMount(() => {
    microsoftClientId = window.localStorage.getItem("starply-microsoft-client-id") ?? "";
    loadSavedLooks();
    loadSavedOutfits();
    loadAppliedOutfit();
    void loadStartupState();
    void loadAvailableMinecraftVersions();
    const runtimeTimer = window.setInterval(() => {
      if (instances.length) void refreshInstanceRuntimes();
    }, 2500);
    return () => {
      window.clearInterval(runtimeTimer);
      if (microsoftLoginTimer !== undefined) window.clearTimeout(microsoftLoginTimer);
      if (noticeTimer !== undefined) window.clearTimeout(noticeTimer);
      if (exploreDebounceTimer !== undefined) window.clearTimeout(exploreDebounceTimer);
      exploreAbortController?.abort();
    };
  });

  async function loadStartupState() {
    try {
      await Promise.all([loadSettings(), reloadAccountState(), loadSavedInstances()]);
    } finally {
      startupLoading = false;
    }
  }

  async function loadAvailableMinecraftVersions() {
    try {
      const response = await fetch("https://api.modrinth.com/v2/tag/game_version");
      if (!response.ok) throw new Error(`O Modrinth respondeu com HTTP ${response.status}.`);
      const payload: unknown = await response.json();
      if (!Array.isArray(payload)) throw new Error("O Modrinth retornou uma lista de versões inválida.");
      availableMinecraftVersions = payload.flatMap((item) =>
        isRecord(item) && typeof item.version === "string" ? [item.version] : [],
      );
    } catch (error) {
      showNotice(`Não foi possível carregar as versões do Minecraft: ${getErrorMessage(error)}`);
      console.error("Falha ao carregar as versões do Minecraft disponíveis.", error);
    }
  }

  async function loadSettings() {
    try {
      const saved = window.localStorage.getItem("starply-settings");
      if (saved) {
        const parsed = JSON.parse(saved) as Partial<LauncherSettings> & {
          controlHeight?: unknown;
          startFullscreen?: unknown;
          discordApplicationId?: unknown;
        };
        const legacyStartFullscreen = parsed.startFullscreen;
        delete parsed.controlHeight;
        delete parsed.startFullscreen;
        delete parsed.discordApplicationId;
        const appearance = { ...defaultSettings.appearance, ...parsed.appearance };
        for (const [key, storedValue] of Object.entries(appearance)) {
          const value = /^#[0-9a-f]{6}$/i.test(storedValue)
            ? `${storedValue}ff`
            : storedValue;
          if (!/^#[0-9a-f]{8}$/i.test(value)) {
            appearance[key as AppearanceKey] = defaultSettings.appearance[key as AppearanceKey];
          } else {
            appearance[key as AppearanceKey] = value;
          }
        }
        settings = {
          ...defaultSettings,
          ...parsed,
          memory: normalizeSetting(parsed.memory, 4, 2, 16),
          startMaximized:
            typeof parsed.startMaximized === "boolean"
              ? parsed.startMaximized
              : legacyStartFullscreen === true,
          requireAccount:
            typeof parsed.requireAccount === "boolean" ? parsed.requireAccount : true,
          discordEnabled:
            typeof parsed.discordEnabled === "boolean" ? parsed.discordEnabled : false,
          hideServerDetails:
            typeof parsed.hideServerDetails === "boolean"
              ? parsed.hideServerDetails
              : defaultSettings.hideServerDetails,
          activitySoundEnabled:
            typeof parsed.activitySoundEnabled === "boolean"
              ? parsed.activitySoundEnabled
              : defaultSettings.activitySoundEnabled,
          messageSoundEnabled:
            typeof parsed.messageSoundEnabled === "boolean"
              ? parsed.messageSoundEnabled
              : defaultSettings.messageSoundEnabled,
          notificationPosition: isNotificationPosition(parsed.notificationPosition)
            ? parsed.notificationPosition
            : defaultSettings.notificationPosition,
          notificationSound: isNotificationSound(parsed.notificationSound)
            ? parsed.notificationSound
            : defaultSettings.notificationSound,
          notificationVolume: normalizeSetting(parsed.notificationVolume, 70, 0, 100),
          notificationBadgeStyle: isNotificationBadgeStyle(parsed.notificationBadgeStyle)
            ? parsed.notificationBadgeStyle
            : defaultSettings.notificationBadgeStyle,
          instanceStorageMode: isInstanceStorageMode(parsed.instanceStorageMode)
            ? parsed.instanceStorageMode
            : defaultSettings.instanceStorageMode,
          zoom: normalizeSetting(parsed.zoom, 100, 80, 125),
          radius: normalizeSetting(parsed.radius, 10, 0, 24),
          appearance,
        };
        appearanceDrafts = { ...appearance };
      }
      if (window.localStorage.getItem("starply-window-startup-v2") !== "true") {
        settings = { ...settings, startMaximized: true };
        window.localStorage.setItem("starply-settings", JSON.stringify(settings));
        window.localStorage.setItem("starply-window-startup-v2", "true");
      }
    } catch (error) {
      settingsError = "Não foi possível carregar as configurações salvas.";
      console.error("Falha ao carregar as configurações do launcher.", error);
    }

    const applyErrors: string[] = [];
    if (isTauri()) {
      const currentWindow = getCurrentWindow();
      try {
        await currentWindow.setFullscreen(false);
        if (settings.startMaximized) await currentWindow.maximize();
        else await currentWindow.unmaximize();
      } catch (error) {
        applyErrors.push(`Não foi possível aplicar o modo maximizado: ${getErrorMessage(error)}`);
        console.error("Falha ao aplicar o modo maximizado do launcher.", error);
      } finally {
        try {
          await currentWindow.show();
        } catch (error) {
          applyErrors.push(`Não foi possível exibir a janela: ${getErrorMessage(error)}`);
          console.error("Falha ao exibir a janela do launcher.", error);
        }
      }
    }
    try {
      await invoke("set_close_to_tray", { enabled: settings.closeToTray });
    } catch (error) {
      applyErrors.push(`Não foi possível alterar o comportamento ao fechar: ${getErrorMessage(error)}`);
      console.error("Falha ao aplicar o comportamento ao fechar o launcher.", error);
    }
    if (settings.discordEnabled) {
      try {
        await syncDiscordPresence(true);
      } catch (error) {
        applyErrors.push(`Não foi possível iniciar o Discord Rich Presence: ${getErrorMessage(error)}`);
        console.error("Falha ao iniciar o Discord Rich Presence.", error);
      }
    }
    if (applyErrors.length) settingsError = applyErrors.join(" ");
  }

  function showMostRecentInstances() {
    instanceSort = "recent";
    instanceTagFilter = null;
    instanceQuery = "";
    navigateToPage("instances");
  }

  function navigateToPage(page: Page) {
    if (activePage === page) return;
    pageHistory = pageHistory.slice(0, pageHistoryIndex + 1);
    pageHistory.push(page);
    pageHistoryIndex = pageHistory.length - 1;
    activePage = page;
    if (page === "explore") void loadExploreProjects();
    else stopExploreSearch();
  }

  function stopExploreSearch() {
    if (exploreDebounceTimer !== undefined) {
      window.clearTimeout(exploreDebounceTimer);
      exploreDebounceTimer = undefined;
    }
    exploreAbortController?.abort();
    exploreAbortController = null;
    exploreRequestId += 1;
    exploreLoading = false;
  }

  function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === "object" && value !== null;
  }

  function isStringArray(value: unknown): value is string[] {
    return Array.isArray(value) && value.every((item) => typeof item === "string");
  }

  function isLauncherInstance(value: unknown): value is LauncherInstance {
    if (!isRecord(value)) return false;
    return (
      typeof value.name === "string" &&
      typeof value.version === "string" &&
      typeof value.style === "string" &&
      isStringArray(value.tags) &&
      typeof value.lastPlayed === "string" &&
      typeof value.lastPlayedRank === "number" &&
      Array.isArray(value.worlds) &&
      Array.isArray(value.servers) &&
      (value.memoryGb === undefined || typeof value.memoryGb === "number") &&
      (value.windowWidth === undefined || typeof value.windowWidth === "number") &&
      (value.windowHeight === undefined || typeof value.windowHeight === "number") &&
      (value.installedProjects === undefined ||
        (Array.isArray(value.installedProjects) &&
          value.installedProjects.every(
            (project) =>
              isRecord(project) &&
              typeof project.projectId === "string" &&
              typeof project.title === "string" &&
              typeof project.projectType === "string" &&
              typeof project.versionNumber === "string",
          )))
    );
  }

  async function loadSavedInstances() {
    try {
      const saved = window.localStorage.getItem("starply-instances");
      const legacyInstances: unknown = saved ? JSON.parse(saved) : null;
      if (
        saved &&
        (!Array.isArray(legacyInstances) || !legacyInstances.every(isLauncherInstance))
      ) {
        throw new Error("A lista de instâncias salvas tem um formato inválido.");
      }

      const result = await invoke<unknown>("load_instances", {
        legacyInstances,
        defaultInstances,
      });
      if (
        !isRecord(result) ||
        !Array.isArray(result.instances) ||
        !result.instances.every(isLauncherInstance)
      ) {
        throw new Error("O arquivo de instâncias tem um formato inválido.");
      }
      instances = result.instances;
      instanceStateLoaded = true;
      if (saved) {
        try {
          window.localStorage.removeItem("starply-instances");
        } catch (error) {
          console.error("Não foi possível remover a cópia importada das instâncias.", error);
        }
      }
    } catch (error) {
      showNotice("Não foi possível carregar as instâncias salvas.");
      console.error("Falha ao carregar as instâncias do launcher.", error);
    }
  }

  async function persistInstances(nextInstances: LauncherInstance[]): Promise<boolean> {
    if (!instanceStateLoaded || instanceSavePending) {
      itemActionError = instanceStateLoaded
        ? "Aguarde o salvamento atual das instâncias."
        : "As instâncias ainda não foram carregadas.";
      showNotice(itemActionError);
      return false;
    }

    async function refreshInstanceRuntimes() {
      const names = new Set([
        ...instances.map((instance) => instance.name),
        ...(logsInstanceName ? [logsInstanceName] : []),
      ]);
      for (const instanceName of names) {
        try {
          const runtime = await invoke<InstanceRuntime>("get_minecraft_runtime", { instanceName });
          runtimeByInstance = { ...runtimeByInstance, [instanceName]: runtime };
        } catch (error) {
          console.error(`Não foi possível consultar a instância "${instanceName}".`, error);
        }
      }
    }
    instanceSavePending = true;
    try {
      const result = await invoke<unknown>("save_instances", { instances: nextInstances });
      if (
        !isRecord(result) ||
        !Array.isArray(result.instances) ||
        !result.instances.every(isLauncherInstance)
      ) {
        throw new Error("O backend retornou um arquivo de instâncias inválido.");
      }
      instances = result.instances;
      return true;
    } catch (error) {
      itemActionError = "Não foi possível salvar as instâncias na pasta de dados do aplicativo.";
      showNotice(itemActionError);
      console.error("Falha ao salvar as instâncias do launcher.", error);
      return false;
    } finally {
      instanceSavePending = false;
    }
  }

  function formatCompactCount(value: number) {
    return new Intl.NumberFormat("pt-BR", {
      notation: "compact",
      maximumFractionDigits: 1,
    }).format(value);
  }

  function formatStorageSize(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    const units = ["KB", "MB", "GB", "TB"];
    let value = bytes;
    let unitIndex = -1;
    do {
      value /= 1024;
      unitIndex += 1;
    } while (value >= 1024 && unitIndex < units.length - 1);
    return `${new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 }).format(value)} ${units[unitIndex]}`;
  }

  async function loadResourceUsage() {
    resourceUsageLoading = true;
    resourceUsageError = "";
    try {
      resourceUsage = await invoke<ResourceUsage>("get_resource_usage");
    } catch (error) {
      resourceUsageError = `Não foi possível calcular o armazenamento: ${getErrorMessage(error)}`;
      console.error("Falha ao calcular o armazenamento usado pelo launcher.", error);
    } finally {
      resourceUsageLoading = false;
    }
  }

  function isModrinthProject(value: unknown): value is ModrinthProject {
    if (!isRecord(value)) return false;
    return (
      typeof value.project_id === "string" &&
      typeof value.project_type === "string" &&
      typeof value.slug === "string" &&
      typeof value.title === "string" &&
      typeof value.description === "string" &&
      typeof value.author === "string" &&
      (typeof value.icon_url === "string" || value.icon_url === null) &&
      typeof value.downloads === "number" &&
      typeof value.follows === "number" &&
      isStringArray(value.versions) &&
      isStringArray(value.categories) &&
      typeof value.date_modified === "string"
    );
  }

  async function loadExploreProjects(loadMore = false) {
    if (exploreDebounceTimer !== undefined) {
      window.clearTimeout(exploreDebounceTimer);
      exploreDebounceTimer = undefined;
    }
    exploreAbortController?.abort();
    const requestId = ++exploreRequestId;
    const controller = new AbortController();
    exploreAbortController = controller;
    exploreLoading = true;
    exploreError = "";
    if (!loadMore) {
      exploreProjects = [];
      exploreTotalHits = 0;
      exploreOffset = 0;
    }

    const facets: string[][] = [[
      exploreCategory === "datapack"
        ? "all_project_types:datapack"
        : `project_type:${exploreCategory}`,
    ]];
    if (exploreLoader) facets.push([`categories:${exploreLoader}`]);
    if (exploreFacet) facets.push([`categories:${exploreFacet}`]);
    if (exploreVersion) facets.push([`versions:${exploreVersion}`]);
    const params = new URLSearchParams({
      query: exploreQuery.trim(),
      facets: JSON.stringify(facets),
      index: exploreSort,
      limit: "24",
      offset: String(loadMore ? exploreOffset : 0),
    });

    try {
      const response = await fetch(`https://api.modrinth.com/v2/search?${params}`, {
        signal: controller.signal,
      });
      if (!response.ok) throw new Error(`Modrinth respondeu com HTTP ${response.status}.`);
      const payload: unknown = await response.json();
      if (!isRecord(payload) || !Array.isArray(payload.hits)) {
        throw new Error("O Modrinth retornou uma resposta inválida.");
      }
      if (requestId !== exploreRequestId) return;
      const hits = payload.hits.filter(isModrinthProject);
      exploreProjects = loadMore ? [...exploreProjects, ...hits] : hits;
      exploreOffset = Number(params.get("offset")) + payload.hits.length;
      exploreTotalHits =
        typeof payload.total_hits === "number" ? payload.total_hits : exploreProjects.length;
    } catch (error) {
      if (controller.signal.aborted) return;
      if (requestId === exploreRequestId) {
        exploreError = `Não foi possível carregar os projetos do Modrinth: ${getErrorMessage(error)}`;
        console.error("Falha ao pesquisar projetos no Modrinth.", error);
      }
    } finally {
      if (requestId === exploreRequestId) {
        exploreLoading = false;
        exploreAbortController = null;
      }
    }
  }

  function scheduleExploreSearch() {
    if (exploreDebounceTimer !== undefined) window.clearTimeout(exploreDebounceTimer);
    exploreDebounceTimer = window.setTimeout(() => {
      exploreDebounceTimer = undefined;
      void loadExploreProjects();
    }, 350);
  }

  function setExploreCategory(category: ExploreCategory) {
    if (exploreCategory === category) return;
    exploreCategory = category;
    exploreFacet = "";
    void loadExploreProjects();
  }

  function isModrinthProjectVersion(value: unknown): value is ModrinthProjectVersion {
    if (!isRecord(value)) return false;
    return (
      typeof value.id === "string" &&
      typeof value.name === "string" &&
      typeof value.version_number === "string" &&
      ["release", "beta", "alpha"].includes(String(value.version_type)) &&
      isStringArray(value.game_versions) &&
      isStringArray(value.loaders) &&
      typeof value.date_published === "string" &&
      Array.isArray(value.files) &&
      value.files.every(
        (file) =>
          isRecord(file) &&
          typeof file.filename === "string" &&
          typeof file.url === "string" &&
          typeof file.primary === "boolean" &&
          typeof file.size === "number",
      )
    );
  }

  function parseModrinthProjectDetails(
    value: unknown,
    fallback: ModrinthProject,
  ): ModrinthProjectDetails {
    if (
      !isRecord(value) ||
      typeof value.id !== "string" ||
      typeof value.title !== "string" ||
      typeof value.slug !== "string" ||
      typeof value.project_type !== "string" ||
      typeof value.description !== "string"
    ) {
      throw new Error("O Modrinth retornou informações inválidas para este projeto.");
    }

    const license =
      isRecord(value.license) &&
      typeof value.license.id === "string" &&
      typeof value.license.name === "string"
        ? { id: value.license.id, name: value.license.name }
        : undefined;
    const gallery = Array.isArray(value.gallery)
      ? value.gallery.flatMap((image) => {
          if (
            !isRecord(image) ||
            typeof image.url !== "string" ||
            !image.url.startsWith("https://cdn.modrinth.com/")
          ) {
            return [];
          }
          return [{
            url: image.url,
            title: typeof image.title === "string" ? image.title : "",
            description: typeof image.description === "string" ? image.description : "",
          }];
        })
      : [];
    return {
      ...fallback,
      project_id: value.id,
      project_type: value.project_type,
      slug: value.slug,
      title: value.title,
      description: value.description,
      icon_url: typeof value.icon_url === "string" ? value.icon_url : null,
      downloads: typeof value.downloads === "number" ? value.downloads : fallback.downloads,
      follows: typeof value.followers === "number" ? value.followers : fallback.follows,
      versions: isStringArray(value.versions) ? value.versions : fallback.versions,
      categories: isStringArray(value.categories) ? value.categories : fallback.categories,
      date_modified: typeof value.updated === "string" ? value.updated : fallback.date_modified,
      body: typeof value.body === "string" ? value.body : fallback.description,
      gallery,
      license,
      source_url: typeof value.source_url === "string" ? value.source_url : null,
      wiki_url: typeof value.wiki_url === "string" ? value.wiki_url : null,
    };
  }

  async function fetchProjectInfo(project: ModrinthProject) {
    const [projectResponse, versionsResponse] = await Promise.all([
      fetch(`https://api.modrinth.com/v2/project/${encodeURIComponent(project.project_id)}`),
      fetch(`https://api.modrinth.com/v2/project/${encodeURIComponent(project.project_id)}/version`),
    ]);
    if (!projectResponse.ok) {
      throw new Error(`O Modrinth respondeu com HTTP ${projectResponse.status} ao carregar o projeto.`);
    }
    if (!versionsResponse.ok) {
      throw new Error(`O Modrinth respondeu com HTTP ${versionsResponse.status} ao carregar as versões.`);
    }
    const projectPayload: unknown = await projectResponse.json();
    const versionsPayload: unknown = await versionsResponse.json();
    if (!Array.isArray(versionsPayload)) {
      throw new Error("O Modrinth retornou informações inválidas para este projeto.");
    }
    return {
      project: parseModrinthProjectDetails(projectPayload, project),
      versions: versionsPayload.filter(isModrinthProjectVersion),
    };
  }

  async function openExploreProject(project: ModrinthProject) {
    exploreSelectedProject = project;
    projectDetailTab = "description";
    projectVersionGameFilter = "";
    projectVersionTypeFilter = "";
    exploreProjectLoading = true;
    exploreProjectError = "";
    exploreProjectVersions = [];
    try {
      const result = await fetchProjectInfo(project);
      exploreSelectedProject = result.project;
      exploreProjectVersions = result.versions;
    } catch (error) {
      exploreProjectError = `Não foi possível carregar os detalhes: ${getErrorMessage(error)}`;
      console.error("Falha ao carregar os detalhes do projeto Modrinth.", error);
    } finally {
      exploreProjectLoading = false;
    }
  }

  function renderProjectMarkdown(markdown: string) {
    const rendered = marked.parse(markdown, { async: false, breaks: true });
    if (typeof rendered !== "string") {
      throw new Error("Não foi possível converter a descrição do projeto.");
    }
    return DOMPurify.sanitize(rendered);
  }

  function handleProjectMarkdownClick(event: MouseEvent | KeyboardEvent) {
    const target = event.target;
    if (!(target instanceof Element)) return;
    const anchor = target.closest("a[href]");
    if (!anchor) return;
    const href = anchor.getAttribute("href");
    if (!href) return;
    let url: URL;
    try {
      url = new URL(href, "https://modrinth.com");
    } catch {
      return;
    }
    if (url.protocol !== "http:" && url.protocol !== "https:") return;
    event.preventDefault();
    externalLinkUrl = url.href;
    externalLinkDialogOpen = true;
  }

  function handleProjectMarkdownKeydown(event: KeyboardEvent) {
    if (event.key === "Enter") handleProjectMarkdownClick(event);
  }

  async function continueToExternalLink() {
    const url = externalLinkUrl;
    externalLinkDialogOpen = false;
    try {
      await openUrl(url);
    } catch (error) {
      showNotice(`Não foi possível abrir o link: ${getErrorMessage(error)}`);
      console.error("Falha ao abrir um link externo.", error);
    }
  }

  async function copyExternalLink() {
    try {
      await navigator.clipboard.writeText(externalLinkUrl);
      externalLinkDialogOpen = false;
      showNotice("Link copiado.");
    } catch (error) {
      showNotice(`Não foi possível copiar o link: ${getErrorMessage(error)}`);
      console.error("Falha ao copiar um link externo.", error);
    }
  }

  function getCompatibleProjectVersions() {
    return exploreProjectVersions.filter(
      (version) =>
        (!selectedGameVersion || version.game_versions.includes(selectedGameVersion)) &&
        (!selectedLoader || version.loaders.includes(selectedLoader)),
    );
  }

  function updateProjectVersionSelection() {
    const loadersForGame = [
      ...new Set(
        exploreProjectVersions
          .filter((version) => !selectedGameVersion || version.game_versions.includes(selectedGameVersion))
          .flatMap((version) => version.loaders),
      ),
    ];
    if (selectedLoader && !loadersForGame.includes(selectedLoader)) {
      selectedLoader = loadersForGame[0] ?? "";
    }
    const compatible = getCompatibleProjectVersions();
    if (!compatible.some((version) => version.id === selectedProjectVersionId)) {
      selectedProjectVersionId = compatible[0]?.id ?? "";
    }
    compatibleProjectVersions = compatible;
  }

  function getInstanceMinecraftVersion(instance: LauncherInstance | undefined) {
    if (!instance) return "";
    if (instance.minecraftVersion) return instance.minecraftVersion;
    return instance.version.match(/\b\d+\.\d+(?:\.\d+)?\b/)?.[0] ?? "";
  }

  function getInstanceLoader(instance: LauncherInstance | undefined) {
    if (!instance) return "";
    if (instance.loader) return instance.loader.toLowerCase();
    return instance.version.match(/\b(fabric|forge|neoforge|quilt)\b/i)?.[0].toLowerCase() ?? "";
  }

  function formatLoaderName(loader: string) {
    return loader ? `${loader[0].toUpperCase()}${loader.slice(1)}` : "";
  }

  $: availableGameVersions = [...new Set(exploreProjectVersions.flatMap((version) => version.game_versions))];
  $: availableLoaders = [...new Set(
    exploreProjectVersions
      .filter((version) => !selectedGameVersion || version.game_versions.includes(selectedGameVersion))
      .flatMap((version) => version.loaders),
  )];

  async function openProjectAction(project: ModrinthProject, action: ProjectAction) {
    projectAction = action;
    projectActionProject = project;
    projectActionBusy = true;
    projectActionError = "";
    projectActionNotice = "";
    projectActionCompleted = false;
    exploreProjectVersions = [];
    try {
      const result = await fetchProjectInfo(project);
      projectActionProject = result.project;
      exploreProjectVersions = result.versions;
      selectedInstanceForProject = instances.find((instance) => instance.name === selectedInstance.name)?.name
        ?? instances[0]?.name
        ?? "";
      const targetInstance = action === "install"
        ? instances.find((instance) => instance.name === selectedInstanceForProject)
        : undefined;
      const targetGameVersion = getInstanceMinecraftVersion(targetInstance);
      const targetLoader = getInstanceLoader(targetInstance);
      const matchingVersion =
        result.versions.find((version) =>
          (!targetGameVersion || version.game_versions.includes(targetGameVersion)) &&
          (!targetLoader || version.loaders.includes(targetLoader)),
        ) ??
        result.versions.find((version) =>
          !targetGameVersion || version.game_versions.includes(targetGameVersion),
        ) ??
        result.versions[0];
      selectedGameVersion =
        targetGameVersion && matchingVersion?.game_versions.includes(targetGameVersion)
          ? targetGameVersion
          : matchingVersion?.game_versions[0] ?? "";
      selectedLoader =
        targetLoader && matchingVersion?.loaders.includes(targetLoader)
          ? targetLoader
          : matchingVersion?.loaders[0] ?? "";
      selectedProjectVersionId = matchingVersion?.id ?? "";
      selectedWorldName = "";
      newInstanceName = project.title;
      updateProjectVersionSelection();
    } catch (error) {
      projectActionError = `Não foi possível carregar as versões: ${getErrorMessage(error)}`;
      console.error("Falha ao preparar uma ação para o projeto Modrinth.", error);
    } finally {
      projectActionBusy = false;
    }
  }

  async function addExploreProjectVersion(version: ModrinthProjectVersion) {
    if (!exploreSelectedProject) return;
    await openProjectAction(exploreSelectedProject, "install");
    if (projectActionBusy || !projectAction) return;
    selectedGameVersion = version.game_versions[0] ?? "";
    selectedLoader = version.loaders[0] ?? "";
    updateProjectVersionSelection();
    if (compatibleProjectVersions.some((candidate) => candidate.id === version.id)) {
      selectedProjectVersionId = version.id;
    }
  }

  function closeProjectAction() {
    if (projectActionBusy) return;
    projectAction = null;
    projectActionProject = null;
    projectActionError = "";
    projectActionNotice = "";
    projectActionCompleted = false;
  }

  async function confirmProjectAction() {
    if (!projectAction || !projectActionProject || projectActionBusy) return;
    updateProjectVersionSelection();
    const version = compatibleProjectVersions.find(
      (item) => item.id === selectedProjectVersionId,
    );
    if (!version) {
      projectActionError = "Não há uma versão compatível com a versão do Minecraft e o modloader selecionados.";
      return;
    }

    let instanceName = selectedInstanceForProject;
    if (projectAction === "create-instance") {
      instanceName = newInstanceName.trim();
      if (instanceName.length < 2 || instanceName.length > 40) {
        projectActionError = "O nome da instância deve ter de 2 a 40 caracteres.";
        return;
      }
      if (instances.some((instance) => instance.name.toLowerCase() === instanceName.toLowerCase())) {
        projectActionError = "Já existe uma instância com esse nome.";
        return;
      }
    } else if (!instances.some((instance) => instance.name === instanceName)) {
      projectActionError = "Selecione uma instância válida.";
      return;
    }
    if (exploreCategory === "datapack" && !selectedWorldName.trim()) {
      projectActionError = "Informe a pasta exata do mundo em que o data pack será instalado.";
      return;
    }
    if (
      (exploreCategory === "mod" || exploreCategory === "modpack") &&
      availableLoaders.length > 0 &&
      !selectedLoader
    ) {
      projectActionError = "Selecione o modloader compatível com este projeto.";
      return;
    }

    projectActionBusy = true;
    projectActionError = "";
    try {
      const installResult = await invoke<ModrinthInstallResult>("install_modrinth_project", {
        versionId: version.id,
        projectType: exploreCategory,
        instanceName,
        storageMode: settings.instanceStorageMode,
        minecraftVersion: selectedGameVersion,
        loader: selectedLoader,
        worldName: selectedWorldName,
      });
      const installedMinecraftVersion = installResult.minecraftVersion || selectedGameVersion;
      const installedLoader = exploreCategory === "modpack"
        ? installResult.loader
        : installResult.loader || selectedLoader;
      const installedProject: InstalledProject = {
        projectId: projectActionProject.project_id,
        title: projectActionProject.title,
        projectType: exploreCategory,
        versionNumber: version.version_number,
      };
      let updatedInstances: LauncherInstance[];
      if (projectAction === "create-instance") {
        const newInstance: LauncherInstance = {
          name: instanceName,
          version: `${installedLoader ? `${formatLoaderName(installedLoader)} ` : ""}${installedMinecraftVersion}`,
          style: "purple",
          tags: [formatLoaderName(installedLoader), "Modpack"].filter(Boolean),
          lastPlayed: "Nunca",
          lastPlayedRank: 0,
          worlds: [],
          servers: [],
          minecraftVersion: installedMinecraftVersion,
          loader: installedLoader,
          installedProjects: [installedProject],
        };
        updatedInstances = [...instances, newInstance];
        selectedInstanceName = newInstance.name;
      } else {
        updatedInstances = instances.map((instance) =>
          instance.name === instanceName
            ? {
                ...instance,
                minecraftVersion: installedMinecraftVersion,
                loader: installedLoader,
                version: `${installedLoader ? `${formatLoaderName(installedLoader)} ` : ""}${installedMinecraftVersion}`,
                installedProjects: [
                  ...(instance.installedProjects ?? []).filter(
                    (item) => item.projectId !== installedProject.projectId,
                  ),
                  installedProject,
                ],
              }
            : instance,
        );
      }
      if (!(await persistInstances(updatedInstances))) {
        throw new Error("Não foi possível salvar as alterações das instâncias.");
      }
      projectActionNotice = `${installResult.filesInstalled} arquivo(s) instalado(s) em ${installResult.path}`;
      projectActionCompleted = true;
      showNotice(
        projectAction === "create-instance"
          ? `A instância "${instanceName}" foi criada com o modpack selecionado.`
          : `"${installedProject.title}" foi adicionado à instância "${instanceName}".`,
      );
    } catch (error) {
      projectActionError = `Não foi possível concluir a instalação: ${getErrorMessage(error)}`;
      console.error("Falha ao instalar um projeto do Modrinth.", error);
    } finally {
      projectActionBusy = false;
    }
  }

  function handleMouseNavigation(event: MouseEvent) {
    if (event.button !== 3 && event.button !== 4) return;
    event.preventDefault();

    const nextIndex = pageHistoryIndex + (event.button === 3 ? -1 : 1);
    if (nextIndex < 0 || nextIndex >= pageHistory.length) return;
    pageHistoryIndex = nextIndex;
    activePage = pageHistory[pageHistoryIndex];
    if (activePage === "explore") void loadExploreProjects();
    else stopExploreSearch();
  }

  async function updateDiscordPresence(enabled: boolean) {
    const previous = settings.discordEnabled;
    settings = { ...settings, discordEnabled: enabled };
    try {
      await syncDiscordPresence(enabled);
      saveSettings();
      settingsError = "";
    } catch (error) {
      settings = { ...settings, discordEnabled: previous };
      settingsError = `Não foi possível atualizar o Discord Rich Presence: ${getErrorMessage(error)}`;
      console.error("Falha ao atualizar o Discord Rich Presence.", error);
    }
  }

  async function syncDiscordPresence(enabled: boolean) {
    await invoke("set_discord_presence", { enabled });
  }

  function clamp(value: number, min: number, max: number): number {
    return Math.min(max, Math.max(min, value));
  }

  function normalizeSetting(value: unknown, fallback: number, min: number, max: number): number {
    if (value === null || value === undefined || !Number.isFinite(Number(value))) return fallback;
    return clamp(Number(value), min, max);
  }

  function isNotificationPosition(value: unknown): value is NotificationPosition {
    return [
      "top-left",
      "top-center",
      "top-right",
      "bottom-left",
      "bottom-center",
      "bottom-right",
    ].includes(String(value));
  }

  function isNotificationSound(value: unknown): value is NotificationSound {
    return ["soft", "bell", "digital"].includes(String(value));
  }

  function isNotificationBadgeStyle(value: unknown): value is NotificationBadgeStyle {
    return value === "count" || value === "dot";
  }

  function isInstanceStorageMode(value: unknown): value is InstanceStorageMode {
    return value === "shared" || value === "separate";
  }

  function getNotificationPositionStyle(position: NotificationPosition) {
    const [vertical, horizontal] = position.split("-") as [
      "top" | "bottom",
      "left" | "center" | "right",
    ];
    const top = vertical === "top" ? "calc(var(--topbar-height) + 12px)" : "auto";
    const bottom = vertical === "bottom" ? "20px" : "auto";
    const left = horizontal === "left" ? "20px" : horizontal === "center" ? "50%" : "auto";
    const right = horizontal === "right" ? "20px" : "auto";
    const translate = horizontal === "center" ? "-50% 0" : "0 0";
    return `--toast-top:${top};--toast-right:${right};--toast-bottom:${bottom};--toast-left:${left};--toast-translate:${translate}`;
  }

  function addNotification(kind: NotificationKind, title: string, message: string) {
    const notification = {
      id: ++notificationSequence,
      title,
      message,
      read: false,
    };
    if (kind === "activity") {
      activityNotifications = [notification, ...activityNotifications].slice(0, 50);
    } else {
      messageNotifications = [notification, ...messageNotifications].slice(0, 50);
    }
    void playNotificationSound(kind);
  }

  function markAllNotificationsRead() {
    activityNotifications = activityNotifications.map((item) => ({ ...item, read: true }));
    messageNotifications = messageNotifications.map((item) => ({ ...item, read: true }));
  }

  function markNotificationRead(kind: NotificationKind, id: number) {
    if (kind === "activity") {
      activityNotifications = activityNotifications.map((item) =>
        item.id === id ? { ...item, read: true } : item,
      );
    } else {
      messageNotifications = messageNotifications.map((item) =>
        item.id === id ? { ...item, read: true } : item,
      );
    }
  }

  function toggleNotificationGroup(kind: NotificationKind) {
    if (kind === "activity") activityExpanded = !activityExpanded;
    else messagesExpanded = !messagesExpanded;
  }

  function playNotificationSound(kind: NotificationKind, preview = false) {
    if (
      !preview &&
      !(kind === "activity" ? settings.activitySoundEnabled : settings.messageSoundEnabled)
    ) {
      return;
    }
    const gain = settings.notificationVolume / 100;
    if (gain === 0) return;

    try {
      const context = new AudioContext();
      const pattern: Record<NotificationSound, { frequencies: number[]; type: OscillatorType }> = {
        soft: { frequencies: [660], type: "sine" },
        bell: { frequencies: [880, 1174], type: "sine" },
        digital: { frequencies: [523, 784], type: "square" },
      };
      const sound = pattern[settings.notificationSound];
      sound.frequencies.forEach((frequency, index) => {
        const oscillator = context.createOscillator();
        const volume = context.createGain();
        const start = context.currentTime + index * 0.13;
        oscillator.type = sound.type;
        oscillator.frequency.setValueAtTime(frequency, start);
        volume.gain.setValueAtTime(0.0001, start);
        volume.gain.exponentialRampToValueAtTime(0.1 * gain, start + 0.015);
        volume.gain.exponentialRampToValueAtTime(0.0001, start + 0.12);
        oscillator.connect(volume);
        volume.connect(context.destination);
        oscillator.start(start);
        oscillator.stop(start + 0.13);
      });
      void context.resume().catch((error: unknown) => {
        console.error("Não foi possível iniciar o áudio de notificação.", error);
      });
      window.setTimeout(() => {
        void context.close().catch((error: unknown) => {
          console.error("Não foi possível encerrar o áudio de notificação.", error);
        });
      }, 500);
    } catch (error) {
      if (settingsModalOpen) {
        settingsError = `Não foi possível reproduzir o som de notificação: ${getErrorMessage(error)}`;
      }
      console.error("Não foi possível reproduzir o som de notificação.", error);
    }
  }

  function saveSettings() {
    settingsError = "";
    try {
      window.localStorage.setItem("starply-settings", JSON.stringify(settings));
    } catch (error) {
      settingsError = "Não foi possível salvar as configurações neste dispositivo.";
      console.error("Falha ao salvar as configurações do launcher.", error);
    }
  }

  function updateSettings(changes: Partial<LauncherSettings>) {
    settings = { ...settings, ...changes };
    saveSettings();
  }

  function updateAppearance(key: AppearanceKey, value: string) {
    const normalized = /^#[0-9a-f]{8}$/i.test(value)
      ? value
      : `${value.slice(0, 7)}${settings.appearance[key].slice(7, 9)}`;
    appearanceDrafts = { ...appearanceDrafts, [key]: normalized.slice(0, 7) };
    settings = { ...settings, appearance: { ...settings.appearance, [key]: normalized } };
    saveSettings();
  }

  function updateAppearanceDraft(key: AppearanceKey, value: string) {
    appearanceDrafts = { ...appearanceDrafts, [key]: value };
    if (/^#[0-9a-f]{6}$/i.test(value)) {
      const hsv = hexToHsv(value);
      colorHue = hsv.hue;
      colorSaturation = hsv.saturation;
      colorValue = hsv.value;
      updateAppearance(key, value);
    }
  }

  function getAppearanceHex(value: string) {
    return value.slice(0, 7);
  }

  function getAppearanceAlpha(value: string) {
    return Number.parseInt(value.slice(7, 9), 16) / 255;
  }

  function getAppearanceAlphaPercent(value: string) {
    return Math.round(getAppearanceAlpha(value) * 100);
  }

  function resetAppearanceColor(key: AppearanceKey) {
    const color = defaultSettings.appearance[key];
    const hsv = hexToHsv(color);
    colorHue = hsv.hue;
    colorSaturation = hsv.saturation;
    colorValue = hsv.value;
    updateAppearance(key, color);
  }

  function updateAppearanceAlpha(key: AppearanceKey, percent: number) {
    const alpha = Math.round((percent / 100) * 255).toString(16).padStart(2, "0");
    updateAppearance(key, `${getAppearanceHex(settings.appearance[key])}${alpha}`);
  }

  function hexToHsv(value: string) {
    const hex = getAppearanceHex(value).slice(1);
    const red = Number.parseInt(hex.slice(0, 2), 16) / 255;
    const green = Number.parseInt(hex.slice(2, 4), 16) / 255;
    const blue = Number.parseInt(hex.slice(4, 6), 16) / 255;
    const max = Math.max(red, green, blue);
    const min = Math.min(red, green, blue);
    const delta = max - min;
    let hue = 0;
    if (delta !== 0) {
      if (max === red) hue = ((green - blue) / delta) % 6;
      else if (max === green) hue = (blue - red) / delta + 2;
      else hue = (red - green) / delta + 4;
      hue = (hue * 60 + 360) % 360;
    }
    return { hue, saturation: max === 0 ? 0 : delta / max, value: max };
  }

  function hsvToHex(hue: number, saturation: number, value: number) {
    const chroma = value * saturation;
    const second = chroma * (1 - Math.abs(((hue / 60) % 2) - 1));
    const match = value - chroma;
    const segment = Math.floor(hue / 60) % 6;
    const channels =
      segment === 0
        ? [chroma, second, 0]
        : segment === 1
          ? [second, chroma, 0]
          : segment === 2
            ? [0, chroma, second]
            : segment === 3
              ? [0, second, chroma]
              : segment === 4
                ? [second, 0, chroma]
                : [chroma, 0, second];
    return `#${channels.map((channel) => Math.round((channel + match) * 255).toString(16).padStart(2, "0")).join("")}`;
  }

  function updateColorPickerColor(key: AppearanceKey, saturation: number, value: number) {
    colorSaturation = clamp(saturation, 0, 1);
    colorValue = clamp(value, 0, 1);
    updateAppearance(key, hsvToHex(colorHue, colorSaturation, colorValue));
  }

  function updateColorPickerFromPointer(event: PointerEvent, key: AppearanceKey) {
    const bounds =
      event.currentTarget instanceof HTMLElement
        ? event.currentTarget.getBoundingClientRect()
        : null;
    if (!bounds || bounds.width === 0 || bounds.height === 0) return;
    const saturation = (event.clientX - bounds.left) / bounds.width;
    const value = 1 - (event.clientY - bounds.top) / bounds.height;
    updateColorPickerColor(key, saturation, value);
  }

  function handleColorPickerKeydown(event: KeyboardEvent, key: AppearanceKey) {
    const step = event.shiftKey ? 0.1 : 0.03;
    let saturation = colorSaturation;
    let value = colorValue;
    if (event.key === "ArrowLeft") saturation -= step;
    else if (event.key === "ArrowRight") saturation += step;
    else if (event.key === "ArrowUp") value += step;
    else if (event.key === "ArrowDown") value -= step;
    else return;
    event.preventDefault();
    updateColorPickerColor(key, saturation, value);
  }

  function openSettingsModal() {
    profileMenuOpen = false;
    notificationsOpen = false;
    itemContextMenu = null;
    settingsSection = "appearance";
    settingsModalOpen = true;
  }

  function closeSettingsModal() {
    closeColorPicker();
    appearanceDrafts = { ...settings.appearance };
    settingsModalOpen = false;
  }

  function toggleColorPicker(key: AppearanceKey, event: MouseEvent) {
    if (activeColorPicker) {
      appearanceDrafts = {
        ...appearanceDrafts,
        [activeColorPicker]: getAppearanceHex(settings.appearance[activeColorPicker]),
      };
    }
    if (activeColorPicker === key) {
      activeColorPicker = null;
      colorPickerPosition = null;
      return;
    }
    const hsv = hexToHsv(settings.appearance[key]);
    colorHue = hsv.hue;
    colorSaturation = hsv.saturation;
    colorValue = hsv.value;
    activeColorPicker = key;
    const zoom = settings.zoom / 100;
    const viewportWidth = window.innerWidth / zoom;
    const viewportHeight = window.innerHeight / zoom;
    const triggerBounds = event.currentTarget instanceof HTMLElement
      ? event.currentTarget.getBoundingClientRect()
      : null;
    if (triggerBounds) {
      colorPickerPosition = {
        left: clamp(triggerBounds.right / zoom - 250, 8, Math.max(8, viewportWidth - 258)),
        top: clamp(triggerBounds.top / zoom - 100, 8, Math.max(8, viewportHeight - 338)),
      };
    }
  }

  function closeColorPicker() {
    if (activeColorPicker) {
      appearanceDrafts = {
        ...appearanceDrafts,
        [activeColorPicker]: getAppearanceHex(settings.appearance[activeColorPicker]),
      };
      activeColorPicker = null;
    }
    colorPickerPosition = null;
    colorPickerDragging = false;
  }

  async function updateStartMaximized(enabled: boolean) {
    const previous = settings.startMaximized;
    settings = { ...settings, startMaximized: enabled };
    try {
      const currentWindow = getCurrentWindow();
      await currentWindow.setFullscreen(false);
      if (enabled) await currentWindow.maximize();
      else await currentWindow.unmaximize();
      saveSettings();
    } catch (error) {
      settings = { ...settings, startMaximized: previous };
      settingsError = `Não foi possível alterar o modo maximizado: ${getErrorMessage(error)}`;
      console.error("Falha ao alterar o modo maximizado.", error);
    }
  }

  async function updateCloseToTray(enabled: boolean) {
    const previous = settings.closeToTray;
    settings = { ...settings, closeToTray: enabled };
    try {
      await invoke("set_close_to_tray", { enabled });
      saveSettings();
    } catch (error) {
      settings = { ...settings, closeToTray: previous };
      settingsError = `Não foi possível alterar o comportamento ao fechar: ${getErrorMessage(error)}`;
      console.error("Falha ao alterar o comportamento ao fechar o launcher.", error);
    }
  }

  function getErrorMessage(error: unknown): string {
    if (typeof error === "string") return error;
    if (error instanceof Error) return error.message;
    return "Ocorreu um erro inesperado.";
  }

  function validateOfflineUsername(value: string): string {
    if (value.length < 3 || value.length > 16) {
      return "O nome deve ter de 3 a 16 caracteres.";
    }
    if (!/^[A-Za-z0-9_]+$/.test(value)) {
      return "Use somente letras, números e underline (_).";
    }
    return "";
  }

  async function reloadAccountState() {
    accountBusy = true;
    accountError = "";
    try {
      accountState = await invoke<AccountState>("load_accounts");
      accountStateLoaded = true;
      if (accountState.accounts.length === 0) {
        accountModalFirstRun = settings.requireAccount;
        accountModalOpen = settings.requireAccount;
      } else {
        accountModalFirstRun = false;
        accountModalOpen = false;
      }
    } catch (error) {
      accountStateLoaded = true;
      accountError = `Não foi possível carregar as contas: ${getErrorMessage(error)}`;
      accountModalFirstRun = settings.requireAccount;
      accountModalOpen = settings.requireAccount;
      if (!settings.requireAccount) showNotice(accountError);
      console.error("Falha ao carregar as contas salvas.", error);
    } finally {
      accountBusy = false;
    }
  }

  function openAccountModal() {
    if (microsoftLoginPrompt) void cancelMicrosoftLogin();
    profileMenuOpen = false;
    notificationsOpen = false;
    accountError = "";
    accountProvider = "offline";
    username = "";
    usernameErrorVisible = false;
    accountModalFirstRun = settings.requireAccount && accountState.accounts.length === 0;
    accountModalOpen = true;
  }

  function closeAccountModal() {
    if (settings.requireAccount && accountState.accounts.length === 0) return;
    if (microsoftLoginPrompt) void cancelMicrosoftLogin();
    accountModalOpen = false;
    accountError = "";
  }

  async function selectAccountProvider(provider: "offline" | "microsoft") {
    if (provider === "offline" && microsoftLoginPrompt) await cancelMicrosoftLogin();
    accountProvider = provider;
    accountError = "";
    microsoftLoginError = "";
  }

  async function beginMicrosoftLogin() {
    if (microsoftLoginBusy) return;
    const clientId = microsoftClientId.trim();
    if (!/^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(clientId)) {
      microsoftLoginError = "Informe um Application (client) ID válido, no formato GUID.";
      return;
    }
    if (microsoftLoginTimer !== undefined) window.clearTimeout(microsoftLoginTimer);
    microsoftLoginTimer = undefined;
    microsoftLoginPrompt = null;
    microsoftLoginError = "";
    microsoftLoginStatus = "Preparando o login Microsoft...";
    microsoftLoginBusy = true;
    try {
      window.localStorage.setItem("starply-microsoft-client-id", clientId);
      microsoftLoginPrompt = await invoke<MicrosoftAuthorizationPrompt>("start_microsoft_login", { clientId });
      microsoftLoginStatus = `Aguardando autorização no navegador. O login expira em ${Math.ceil(microsoftLoginPrompt.expiresIn / 60)} min.`;
      try {
        await openUrl(microsoftLoginPrompt.authorizationUrl);
      } catch (error) {
        microsoftLoginError = `Não foi possível abrir o navegador: ${getErrorMessage(error)}`;
        console.error("Falha ao abrir a página de login Microsoft.", error);
      }
    } catch (error) {
      microsoftLoginError = getErrorMessage(error);
      console.error("Falha ao iniciar o login Microsoft.", error);
    } finally {
      microsoftLoginBusy = false;
      if (microsoftLoginPrompt) {
        microsoftLoginTimer = window.setTimeout(
          () => void pollMicrosoftLogin(),
          Math.max(1, microsoftLoginPrompt.interval) * 1000,
        );
      }
    }
  }

  async function openMicrosoftAuthorization() {
    if (!microsoftLoginPrompt) return;
    try {
      await openUrl(microsoftLoginPrompt.authorizationUrl);
    } catch (error) {
      microsoftLoginError = `Não foi possível abrir o navegador: ${getErrorMessage(error)}`;
      console.error("Falha ao abrir a página de login Microsoft.", error);
    }
  }

  async function pollMicrosoftLogin() {
    if (!microsoftLoginPrompt || microsoftLoginBusy) return;
    if (microsoftLoginTimer !== undefined) window.clearTimeout(microsoftLoginTimer);
    microsoftLoginTimer = undefined;
    microsoftLoginBusy = true;
    let nextPollInterval: number | null = null;
    try {
      const result = await invoke<MicrosoftLoginPollResult>("poll_microsoft_login");
      if (result.status === "complete" && result.accountState) {
        accountState = result.accountState;
        accountStateLoaded = true;
        accountModalOpen = false;
        profileMenuOpen = false;
        accountProvider = "offline";
        microsoftLoginPrompt = null;
        microsoftLoginStatus = "";
        microsoftLoginError = "";
        addNotification("message", "Conta Microsoft adicionada", "Minecraft: Java Edition está pronto para iniciar.");
      } else {
        microsoftLoginStatus = "Aguardando confirmação da conta Microsoft...";
        nextPollInterval = result.interval;
      }
    } catch (error) {
      microsoftLoginError = getErrorMessage(error);
      console.error("Falha ao verificar o login Microsoft.", error);
    } finally {
      microsoftLoginBusy = false;
      if (microsoftLoginPrompt && nextPollInterval !== null) {
        microsoftLoginTimer = window.setTimeout(
          () => void pollMicrosoftLogin(),
          Math.max(1, nextPollInterval) * 1000,
        );
      }
    }
  }

  async function cancelMicrosoftLogin() {
    if (microsoftLoginTimer !== undefined) window.clearTimeout(microsoftLoginTimer);
    microsoftLoginTimer = undefined;
    try {
      await invoke("cancel_microsoft_login");
    } catch (error) {
      microsoftLoginError = `Não foi possível cancelar o login: ${getErrorMessage(error)}`;
      console.error("Falha ao cancelar o login Microsoft.", error);
    } finally {
      microsoftLoginPrompt = null;
      microsoftLoginBusy = false;
      microsoftLoginStatus = "";
    }
  }

  async function createOfflineAccount(event: SubmitEvent) {
    event.preventDefault();
    usernameErrorVisible = true;
    const validationError = validateOfflineUsername(username);
    if (validationError) return;

    accountBusy = true;
    accountError = "";
    try {
      accountState = await invoke<AccountState>("add_offline_account", { username });
      addNotification("message", "Conta adicionada", `A conta ${username} foi adicionada ao launcher.`);
      username = "";
      usernameErrorVisible = false;
      accountModalOpen = false;
      profileMenuOpen = false;
    } catch (error) {
      accountError = getErrorMessage(error);
      console.error("Falha ao adicionar a conta offline.", error);
    } finally {
      accountBusy = false;
    }
  }

  async function activateAccount(uuid: string) {
    accountError = "";
    try {
      accountState = await invoke<AccountState>("set_active_account", { uuid });
      profileMenuOpen = false;
    } catch (error) {
      accountError = getErrorMessage(error);
      console.error("Falha ao trocar a conta ativa.", error);
    }
  }

  function requestAccountDeletion(account: LauncherAccount) {
    accountPendingDeletion = account;
    profileMenuOpen = false;
    accountError = "";
  }

  function closeAccountDeletion() {
    if (deletingAccount) return;
    accountPendingDeletion = null;
    accountError = "";
  }

  async function confirmAccountDeletion() {
    if (!accountPendingDeletion || deletingAccount) return;

    const account = accountPendingDeletion;
    deletingAccount = true;
    try {
      accountState = await invoke<AccountState>("remove_account", { uuid: account.uuid });
      addNotification("message", "Conta removida", `A conta ${account.username} foi removida do launcher.`);
      accountPendingDeletion = null;
      if (accountState.accounts.length === 0) {
        accountModalFirstRun = settings.requireAccount;
        accountModalOpen = true;
      }
    } catch (error) {
      accountError = getErrorMessage(error);
      console.error("Falha ao remover a conta.", error);
    } finally {
      deletingAccount = false;
    }
  }

  function toggleNotifications() {
    notificationsOpen = !notificationsOpen;
    profileMenuOpen = false;
    if (notificationsOpen) {
      activityExpanded = false;
      messagesExpanded = false;
    }
  }

  function openItemContextMenu(event: MouseEvent, kind: ItemKind, name: string) {
    event.preventDefault();
    openItemActions(event, kind, name);
  }

  function openItemActions(event: MouseEvent, kind: ItemContextKind, name: string) {
    event.preventDefault();
    event.stopPropagation();
    const zoom = settings.zoom / 100;
    const viewportWidth = window.innerWidth / zoom;
    const viewportHeight = window.innerHeight / zoom;
    itemContextMenu = {
      kind,
      name,
      x: clamp(event.clientX / zoom, 8, Math.max(8, viewportWidth - 188)),
      y: clamp(event.clientY / zoom, 8, Math.max(8, viewportHeight - 100)),
    };
    activeInstanceMenu = null;
    activeLockerMenu = null;
    notificationsOpen = false;
  }

  function openServerContextMenu(event: MouseEvent, server: SavedServerReference) {
    contextServer = server;
    openItemActions(event, "server", server.name);
  }

  function editItemFromContext() {
    if (!itemContextMenu) return;
    if (itemContextMenu.kind === "server") {
      if (!contextServer) return;
      serverEditTarget = { instanceName: contextServer.instanceName, address: contextServer.address };
      newServerName = contextServer.name;
      newServerAddress = contextServer.address;
      serverFormError = "";
      addServerOpen = true;
      itemContextMenu = null;
      return;
    }
    itemEditor = { kind: itemContextMenu.kind, name: itemContextMenu.name };
    itemNameDraft = itemContextMenu.name;
    itemActionError = "";
    itemContextMenu = null;
  }

  function requestItemDeletionFromContext() {
    if (!itemContextMenu) return;
    if (itemContextMenu.kind === "server") {
      if (!contextServer) return;
      serverPendingDeletion = contextServer;
      itemContextMenu = null;
      return;
    }
    itemPendingDeletion = { kind: itemContextMenu.kind, name: itemContextMenu.name };
    itemActionError = "";
    itemContextMenu = null;
  }

  function closeItemEditor() {
    itemEditor = null;
    itemActionError = "";
  }

  async function saveItemEdit(event: SubmitEvent) {
    event.preventDefault();
    if (!itemEditor) return;
    const nextName = itemNameDraft.trim();
    if (!nextName) {
      itemActionError = "Informe um nome.";
      return;
    }

    const otherNames =
      itemEditor.kind === "instance"
        ? instances.filter((instance) => instance.name !== itemEditor?.name).map((instance) => instance.name)
        : outfits.filter((outfit) => outfit.name !== itemEditor?.name).map((outfit) => outfit.name);
    if (otherNames.some((name) => name.toLocaleLowerCase() === nextName.toLocaleLowerCase())) {
      itemActionError = "Já existe um item com esse nome.";
      return;
    }

    if (itemEditor.kind === "instance") {
      if (!(await persistInstances(instances.map((instance) =>
          instance.name === itemEditor?.name ? { ...instance, name: nextName } : instance,
        )))) return;
      if (selectedInstanceName === itemEditor.name) selectedInstanceName = nextName;
    } else {
      const updatedOutfits = outfits.map((outfit) =>
        outfit.name === itemEditor?.name ? { ...outfit, name: nextName } : outfit,
      );
      if (!persistOutfits(updatedOutfits)) return;
      if (selectedOutfitName === itemEditor.name) selectedOutfitName = nextName;
      if (appliedOutfitName === itemEditor.name) setAppliedOutfit(nextName);
      if (savedLookNames.includes(itemEditor.name)) {
        persistSavedLookNames(
          savedLookNames.map((name) => (name === itemEditor?.name ? nextName : name)),
        );
      }
    }

    closeItemEditor();
  }

  function cancelItemDeletion() {
    itemPendingDeletion = null;
    itemActionError = "";
  }

  async function confirmItemDeletion() {
    if (!itemPendingDeletion) return;
    const target = itemPendingDeletion;
    if (target.kind === "instance") {
      if (instances.length <= 1) {
        itemActionError = "O launcher precisa manter pelo menos uma instância.";
        return;
      }
      if (!(await persistInstances(instances.filter((instance) => instance.name !== target.name)))) return;
      if (selectedInstanceName === target.name) selectedInstanceName = instances[0].name;
    } else {
      const remainingOutfits = outfits.filter((outfit) => outfit.name !== target.name);
      if (!persistOutfits(remainingOutfits)) return;
      if (savedLookNames.includes(target.name)) {
        persistSavedLookNames(savedLookNames.filter((name) => name !== target.name));
      }
      if (selectedOutfitName === target.name) selectedOutfitName = remainingOutfits[0]?.name ?? "";
      if (appliedOutfitName === target.name) setAppliedOutfit(remainingOutfits[0]?.name ?? "");
    }
    itemPendingDeletion = null;
    itemActionError = "";
  }

  function persistSavedLookNames(names: string[]) {
    try {
      window.localStorage.setItem("starply-saved-looks", JSON.stringify(names));
      savedLookNames = names;
    } catch (error) {
      showNotice("Não foi possível salvar as alterações dos Looks neste dispositivo.");
      console.error("Falha ao atualizar os looks salvos.", error);
    }
  }

  function recordFloatingMenuPointerDown(event: PointerEvent) {
    const target = event.target;
    pointerDownInsideFloatingMenu =
      target instanceof Element &&
      Boolean(target.closest(".profile-area, .notification-area, .item-context-menu, .toolbar-popover, .color-picker-popover, .explore-version-select"));
    pointerDownInsideSettings =
      target instanceof Element && Boolean(target.closest(".settings-modal"));
  }

  function closeFloatingMenusOnOutsideClick(event: MouseEvent) {
    if (pointerDownInsideFloatingMenu) {
      pointerDownInsideFloatingMenu = false;
      return;
    }
    const target = event.target;
    if (!(target instanceof Element)) {
      profileMenuOpen = false;
      notificationsOpen = false;
      itemContextMenu = null;
      closeColorPicker();
      activeInstanceMenu = null;
      activeLockerMenu = null;
      exploreVersionMenuOpen = false;
      return;
    }
    if (!target.closest(".profile-area")) profileMenuOpen = false;
    if (!target.closest(".notification-area")) notificationsOpen = false;
    if (!target.closest(".item-context-menu, .instance-actions-button")) itemContextMenu = null;
    if (!target.closest(".color-setting-controls") && !target.closest(".color-picker-popover")) closeColorPicker();
    if (!target.closest(".instance-tools")) activeInstanceMenu = null;
    if (!target.closest(".locker-tools")) activeLockerMenu = null;
    if (!target.closest(".explore-version-select")) exploreVersionMenuOpen = false;
  }

  function showNotice(message: string) {
    const unavailable = message.toLowerCase().includes("ainda não está disponível");
    addNotification(
      "activity",
      unavailable ? "Ação indisponível" : "Atividade do launcher",
      message,
    );
    notice = message;
    if (noticeTimer !== undefined) window.clearTimeout(noticeTimer);
    noticeTimer = window.setTimeout(() => {
      notice = "";
      noticeTimer = undefined;
    }, 3500);
  }

  async function launchInstance(name: string) {
    selectedInstanceName = name;
    const instance = instances.find((item) => item.name === name);
    if (!instance) {
      showNotice("A instância selecionada não foi encontrada.");
      return;
    }
    const runtime = runtimeByInstance[name];
    if (runtime?.status === "running") {
      try {
        const stopped = await invoke<InstanceRuntime>("stop_minecraft", { instanceName: name });
        runtimeByInstance = { ...runtimeByInstance, [name]: stopped };
      } catch (error) {
        showNotice(`Não foi possível parar a instância: ${getErrorMessage(error)}`);
        console.error(`Falha ao parar a instância "${name}".`, error);
      }
      return;
    }
    if (launchPendingName === name || runtime?.status === "stopping") return;
    if (!activeAccount) {
      showNotice("Adicione uma conta antes de iniciar o Minecraft.");
      openAccountModal();
      return;
    }
    launchPendingName = name;
    runtimeByInstance = {
      ...runtimeByInstance,
      [name]: {
        instanceName: name,
        status: "preparing",
        pid: null,
        exitCode: null,
        logs: [],
      },
    };
    try {
      const result = await invoke<InstanceRuntime>("launch_minecraft", {
        instanceName: instance.name,
        minecraftVersion: instance.minecraftVersion ?? getInstanceMinecraftVersion(instance),
        loader: instance.loader ?? getInstanceLoader(instance),
        storageMode: settings.instanceStorageMode,
        accountUuid: activeAccount.uuid,
        memoryGb: instance.memoryGb ?? settings.memory,
        serverAddress: null,
        windowWidth: instance.windowWidth ?? 854,
        windowHeight: instance.windowHeight ?? 480,
      });
      runtimeByInstance = { ...runtimeByInstance, [name]: result };
      showNotice(`Minecraft iniciado para "${name}".`);
      void persistInstances(instances.map((saved) =>
        saved.name === name
          ? { ...saved, lastPlayed: "Agora", lastPlayedRank: Date.now() }
          : saved,
      ));
    } catch (error) {
      runtimeByInstance = {
        ...runtimeByInstance,
        [name]: { ...runtimeByInstance[name], status: "error", logs: [getErrorMessage(error)] },
      };
      showNotice(`Não foi possível iniciar o Minecraft: ${getErrorMessage(error)}`);
    } finally {
      launchPendingName = "";
    }
  }

  function openInstanceConfiguration(name = selectedInstance.name) {
    const instance = instances.find((item) => item.name === name);
    if (!instance) return;
    instanceConfigName = name;
    instanceConfigMemory = instance.memoryGb ?? settings.memory;
    instanceConfigWidth = instance.windowWidth ?? 854;
    instanceConfigHeight = instance.windowHeight ?? 480;
    instanceConfigOpen = true;
  }

  async function saveInstanceConfiguration(event: SubmitEvent) {
    event.preventDefault();
    const width = Math.round(instanceConfigWidth);
    const height = Math.round(instanceConfigHeight);
    const memory = Number(instanceConfigMemory);
    if (!Number.isInteger(memory) || memory < 2 || memory > 16) {
      showNotice("A memória deve ficar entre 2 e 16 GB.");
      return;
    }
    if (width < 320 || width > 7680 || height < 240 || height > 4320) {
      showNotice("A resolução deve ficar entre 320×240 e 7680×4320.");
      return;
    }
    const saved = await persistInstances(instances.map((instance) =>
      instance.name === instanceConfigName
        ? {
            ...instance,
            memoryGb: memory,
            windowWidth: width,
            windowHeight: height,
          }
        : instance,
    ));
    if (saved) {
      instanceConfigOpen = false;
      showNotice(`Configurações de "${instanceConfigName}" salvas.`);
    }
  }

  async function openInstanceContentFolder(folder: "mods" | "resourcepacks") {
    try {
      await invoke("open_instance_folder", {
        instanceName: instanceConfigName,
        storageMode: settings.instanceStorageMode,
        folder,
      });
    } catch (error) {
      showNotice(`Não foi possível abrir a pasta: ${getErrorMessage(error)}`);
    }
  }

  async function openInstanceLogs(name: string) {
    logsInstanceName = name;
    try {
      const runtime = await invoke<InstanceRuntime>("get_minecraft_runtime", { instanceName: name });
      runtimeByInstance = { ...runtimeByInstance, [name]: runtime };
    } catch (error) {
      showNotice(`Não foi possível carregar os logs: ${getErrorMessage(error)}`);
    }
  }

  function openServerCreator() {
    newServerName = "";
    newServerAddress = "";
    serverEditTarget = null;
    serverFormError = "";
    addServerOpen = true;
  }

  function closeServerForm() {
    addServerOpen = false;
    serverEditTarget = null;
    serverFormError = "";
  }

  function closeLockerImport() {
    lockerImportOpen = false;
    selectedLockerFile = null;
    outfitImportError = "";
    if (lockerFileInput) lockerFileInput.value = "";
  }

  async function saveServer(event: SubmitEvent) {
    event.preventDefault();
    const name = newServerName.trim();
    const address = newServerAddress.trim();
    if (!name || !address || /[\\/\s]/.test(address)) {
      serverFormError = "Informe um nome e um endereço de servidor válido.";
      return;
    }
    const targetInstanceName = serverEditTarget?.instanceName ?? selectedInstance.name;
    if (serverEditTarget && !instances.some((instance) =>
      instance.name === serverEditTarget?.instanceName &&
      instance.servers.some((server) => server.address.toLowerCase() === serverEditTarget?.address.toLowerCase()),
    )) {
      serverFormError = "Este servidor não está mais salvo na instância.";
      return;
    }
    const updated = instances.map((instance) => {
      if (instance.name !== targetInstanceName) return instance;
      const previousServer = serverEditTarget
        ? instance.servers.find((server) => server.address.toLowerCase() === serverEditTarget?.address.toLowerCase())
        : undefined;
      const servers = instance.servers.filter((server) => server.address.toLowerCase() !== address.toLowerCase());
      if (serverEditTarget) {
        return {
          ...instance,
          servers: servers.filter((server) => server.address.toLowerCase() !== serverEditTarget?.address.toLowerCase())
            .concat([{ name, address, lastPlayed: previousServer?.lastPlayed ?? "Nunca" }]),
        };
      }
      return { ...instance, servers: [{ name, address, lastPlayed: "Nunca" }, ...servers] };
    });
    if (await persistInstances(updated)) {
      addServerOpen = false;
      serverFormError = "";
      showNotice(serverEditTarget ? `Servidor "${name}" atualizado.` : `Servidor "${name}" salvo.`);
      serverEditTarget = null;
    }
  }

  async function deleteServerFromContext() {
    if (!serverPendingDeletion || serverBusy) return;
    const target = serverPendingDeletion;
    serverBusy = true;
    try {
      const updated = instances.map((instance) => instance.name === target.instanceName
        ? {
            ...instance,
            servers: instance.servers.filter((server) =>
              server.address.toLowerCase() !== target.address.toLowerCase(),
            ),
          }
        : instance,
      );
      if (await persistInstances(updated)) {
        serverPendingDeletion = null;
        showNotice(`Servidor "${target.name}" excluído.`);
      }
    } finally {
      serverBusy = false;
    }
  }

  function cancelServerDeletion() {
    if (!serverBusy) serverPendingDeletion = null;
  }

  async function joinServer(instanceName: string, serverAddress: string) {
    const instance = instances.find((item) => item.name === instanceName);
    if (!instance) return;
    selectedInstanceName = instanceName;
    if (!activeAccount) {
      showNotice("Adicione uma conta antes de iniciar o Minecraft.");
      openAccountModal();
      return;
    }
    try {
      launchPendingName = instanceName;
      runtimeByInstance = {
        ...runtimeByInstance,
        [instanceName]: {
          instanceName,
          status: "preparing",
          pid: null,
          exitCode: null,
          logs: [],
        },
      };
      const runtime = await invoke<InstanceRuntime>("launch_minecraft", {
        instanceName,
        minecraftVersion: instance.minecraftVersion ?? getInstanceMinecraftVersion(instance),
        loader: instance.loader ?? getInstanceLoader(instance),
        storageMode: settings.instanceStorageMode,
        accountUuid: activeAccount.uuid,
        memoryGb: instance.memoryGb ?? settings.memory,
        serverAddress,
        windowWidth: instance.windowWidth ?? 854,
        windowHeight: instance.windowHeight ?? 480,
      });
      runtimeByInstance = { ...runtimeByInstance, [instanceName]: runtime };
      await persistInstances(instances.map((item) =>
        item.name === instanceName
          ? {
              ...item,
              lastPlayed: "Agora",
              lastPlayedRank: Date.now(),
              servers: item.servers.map((server) =>
                server.address === serverAddress ? { ...server, lastPlayed: "Agora" } : server,
              ),
            }
          : item,
      ));
    } catch (error) {
      const message = getErrorMessage(error);
      runtimeByInstance = {
        ...runtimeByInstance,
        [instanceName]: {
          instanceName,
          status: "error",
          pid: null,
          exitCode: null,
          logs: [message],
        },
      };
      showNotice(`Não foi possível entrar no servidor: ${message}`);
    } finally {
      launchPendingName = "";
    }
  }

  function openInstanceCreator() {
    newStandaloneInstanceName = "";
    newStandaloneMinecraftVersion = "1.21.11";
    newStandaloneLoader = "fabric";
    instanceCreatorOpen = true;
  }

  async function createStandaloneInstance(event: SubmitEvent) {
    event.preventDefault();
    const name = newStandaloneInstanceName.trim();
    if (name.length < 2 || name.length > 40) {
      showNotice("O nome da instância deve ter de 2 a 40 caracteres.");
      return;
    }
    if (instances.some((instance) => instance.name.toLowerCase() === name.toLowerCase())) {
      showNotice("Já existe uma instância com esse nome.");
      return;
    }
    const nextInstance: LauncherInstance = {
      name,
      version: `${newStandaloneLoader ? `${formatLoaderName(newStandaloneLoader)} ` : ""}${newStandaloneMinecraftVersion}`,
      style: "purple",
      tags: [formatLoaderName(newStandaloneLoader), "Vanilla"].filter(Boolean),
      lastPlayed: "Nunca",
      lastPlayedRank: 0,
      worlds: [],
      servers: [],
      minecraftVersion: newStandaloneMinecraftVersion,
      loader: newStandaloneLoader,
      installedProjects: [],
    };
    if (!(await persistInstances([...instances, nextInstance]))) return;
    selectedInstanceName = name;
    instanceCreatorOpen = false;
    showNotice(`A instância "${name}" foi criada.`);
  }

  function openGroupCreator() {
    newGroupName = "";
    groupCreatorOpen = true;
  }

  function createInstanceGroup(event: SubmitEvent) {
    event.preventDefault();
    const name = newGroupName.trim();
    if (name.length < 2 || name.length > 40) {
      showNotice("O nome do grupo deve ter de 2 a 40 caracteres.");
      return;
    }
    const groups = readInstanceGroups();
    if (groups.some((group) => group.name.toLowerCase() === name.toLowerCase())) {
      showNotice("Já existe um grupo com esse nome.");
      return;
    }
    const selectedNames = groupSelectedNames.filter((selected) =>
      instances.some((instance) => instance.name === selected),
    );
    if (!selectedNames.length) {
      showNotice("Selecione ao menos uma instância para o grupo.");
      return;
    }
    groups.push({ name, instances: selectedNames });
    try {
      window.localStorage.setItem("starply-instance-groups", JSON.stringify(groups));
      groupCreatorOpen = false;
      groupSelectionMode = false;
      groupSelectedNames = [];
      showNotice(`O grupo "${name}" foi criado.`);
    } catch (error) {
      showNotice("Não foi possível salvar o grupo.");
      console.error("Falha ao criar grupo de instâncias.", error);
    }
  }

  function readInstanceGroups(): { name: string; instances: string[] }[] {
    try {
      const saved = window.localStorage.getItem("starply-instance-groups");
      if (!saved) return [];
      const parsed: unknown = JSON.parse(saved);
      return Array.isArray(parsed)
        ? parsed.filter((group): group is { name: string; instances: string[] } =>
            typeof group === "object" &&
            group !== null &&
            typeof (group as { name?: unknown }).name === "string" &&
            Array.isArray((group as { instances?: unknown }).instances),
          )
        : [];
    } catch {
      return [];
    }
  }

  function showInstance(name: string) {
    selectedInstanceName = name;
    navigateToPage("instances");
  }

  function selectInstance(name: string) {
    selectedInstanceName = name;
  }

  function toggleGroupInstance(name: string) {
    groupSelectedNames = groupSelectedNames.includes(name)
      ? groupSelectedNames.filter((selected) => selected !== name)
      : [...groupSelectedNames, name];
  }

  function handleGroupButton() {
    if (!groupSelectionMode) {
      groupSelectionMode = true;
      groupSelectedNames = [];
      showNotice("Use os seletores das instâncias para escolher o grupo.");
      return;
    }
    if (groupSelectedNames.length) {
      openGroupCreator();
      return;
    }
    groupSelectionMode = false;
  }

  function openInstanceMenu(menu: "tags" | "filters") {
    activeInstanceMenu = activeInstanceMenu === menu ? null : menu;
  }

  function openLockerMenu(menu: "tags" | "filters") {
    activeLockerMenu = activeLockerMenu === menu ? null : menu;
  }

  function selectOutfit(name: string) {
    selectedOutfitName = name;
  }

  function getOutfitImage(outfit: LockerOutfit, size: number) {
    if (outfit.imagePath && isTauri()) return convertFileSrc(outfit.imagePath);
    return `https://mc-heads.net/body/${encodeURIComponent(activeAccount?.username ?? outfit.name)}/${size}.png`;
  }

  function getOutfitSkinSource(outfit: LockerOutfit) {
    if (!outfit.imagePath) return "";
    return isTauri() ? convertFileSrc(outfit.imagePath) : outfit.imagePath;
  }

  function toggleOutfitFavorite(name: string, event: MouseEvent) {
    event.stopPropagation();
    const updated = outfits.map((outfit) =>
      outfit.name === name ? { ...outfit, favorite: !outfit.favorite } : outfit,
    );
    persistOutfits(updated);
  }

  function persistOutfits(updated: LockerOutfit[]) {
    try {
      window.localStorage.setItem("starply-outfits", JSON.stringify(updated));
      outfits = updated;
      return true;
    } catch (error) {
      showNotice("Não foi possível salvar os visuais neste dispositivo.");
      console.error("Falha ao salvar visuais.", error);
      return false;
    }
  }

  function loadSavedOutfits() {
    try {
      const saved = window.localStorage.getItem("starply-outfits");
      if (!saved) return;
      const parsed: unknown = JSON.parse(saved);
      if (
        !Array.isArray(parsed) ||
        !parsed.every((outfit) =>
          isRecord(outfit) &&
          typeof outfit.name === "string" &&
          typeof outfit.style === "string" &&
          typeof outfit.category === "string" &&
          typeof outfit.favorite === "boolean" &&
          isStringArray(outfit.tags) &&
          (outfit.imagePath === undefined || typeof outfit.imagePath === "string"),
        )
      ) {
        throw new Error("Os visuais salvos têm um formato inválido.");
      }
      outfits = parsed as LockerOutfit[];
    } catch (error) {
      showNotice("Não foi possível carregar os visuais salvos.");
      console.error("Falha ao carregar os visuais salvos.", error);
    }
  }

  function loadAppliedOutfit() {
    try {
      const saved = window.localStorage.getItem("starply-applied-outfit");
      if (saved && outfits.some((outfit) => outfit.name === saved)) {
        appliedOutfitName = saved;
      } else if (saved) {
        window.localStorage.removeItem("starply-applied-outfit");
      }
    } catch (error) {
      showNotice("Não foi possível carregar o visual selecionado.");
      console.error("Falha ao carregar o visual selecionado.", error);
    }
  }

  function setAppliedOutfit(name: string): boolean {
    appliedOutfitName = name;
    try {
      if (name) window.localStorage.setItem("starply-applied-outfit", name);
      else window.localStorage.removeItem("starply-applied-outfit");
      return true;
    } catch (error) {
      showNotice("A prévia foi atualizada, mas não foi possível salvar o visual selecionado.");
      console.error("Falha ao salvar o visual selecionado.", error);
      return false;
    }
  }

  function loadSavedLooks() {
    try {
      const saved = window.localStorage.getItem("starply-saved-looks");
      if (!saved) return;
      const parsed: unknown = JSON.parse(saved);
      if (!Array.isArray(parsed) || !parsed.every((name) => typeof name === "string")) {
        throw new Error("Os looks salvos têm um formato inválido.");
      }
      savedLookNames = parsed;
    } catch (error) {
      showNotice("Não foi possível carregar os looks salvos.");
      console.error("Falha ao carregar os looks salvos.", error);
    }
  }

  function saveSelectedLook() {
    const updatedLooks = savedLookNames.includes(selectedOutfitName)
      ? savedLookNames
      : [...savedLookNames, selectedOutfitName];
    try {
      window.localStorage.setItem("starply-saved-looks", JSON.stringify(updatedLooks));
      savedLookNames = updatedLooks;
      showNotice(`"${selectedOutfitName}" foi salvo em Looks neste dispositivo.`);
    } catch (error) {
      showNotice("Não foi possível salvar este look neste dispositivo.");
      console.error("Falha ao salvar um look.", error);
    }
  }

  function applySelectedOutfit() {
    if (!setAppliedOutfit(selectedOutfitName)) return;
    showNotice(`Prévia de "${selectedOutfitName}" atualizada.`);
  }

  function openLockerImport() {
    newOutfitName = "";
    newOutfitTags = "";
    newOutfitType = "classic";
    selectedLockerFile = null;
    outfitImportError = "";
    lockerImportOpen = true;
  }

  function selectLockerFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    selectedLockerFile = input.files?.[0] ?? null;
    outfitImportError = "";
  }

  async function saveLockerAsset(event: SubmitEvent) {
    event.preventDefault();
    outfitImportError = "";
    if (!newOutfitName.trim()) {
      outfitImportError = "Informe um nome para o visual.";
      return;
    }
    if (!selectedLockerFile) {
      outfitImportError = "Selecione uma imagem para continuar.";
      return;
    }

    outfitImportBusy = true;
    try {
      await importLockerAsset(lockerCategory === "Capas" ? "capes" : "skins", selectedLockerFile);
    } finally {
      outfitImportBusy = false;
    }
  }

  async function importLockerAsset(kind: "skins" | "capes", file: File) {
    try {
      if (!["image/png", "image/jpeg", "image/webp"].includes(file.type)) {
        throw new Error("Use uma imagem PNG, JPEG ou WebP.");
      }
      if (kind === "skins") {
        if (file.type !== "image/png") {
          throw new Error("As skins do Minecraft precisam estar no formato PNG.");
        }
        const texture = await createImageBitmap(file);
        const validDimensions =
          (texture.width === 64 && texture.height === 64) ||
          (texture.width === 64 && texture.height === 32);
        texture.close();
        if (!validDimensions) {
          throw new Error("A skin precisa ter 64×64 ou 64×32 pixels.");
        }
      }
      const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
      const name = newOutfitName.trim();
      const path = await invoke<string>("save_locker_asset", {
        kind,
        name,
        filename: file.name,
        bytes,
      });
      const nextOutfits = [
        ...outfits.filter((outfit) => outfit.name !== name),
        {
          name,
          style: newOutfitType,
          category: lockerCategory,
          favorite: false,
          tags: newOutfitTags.split(",").map((tag) => tag.trim()).filter(Boolean),
          imagePath: path,
        },
      ];
      if (!persistOutfits(nextOutfits)) return;
      selectedOutfitName = name;
      lockerImportOpen = false;
      selectedLockerFile = null;
      if (lockerFileInput) lockerFileInput.value = "";
      showNotice(`${kind === "skins" ? "Skin" : "Capa"} salva em ${path}`);
    } catch (error) {
      outfitImportError = `Não foi possível importar o visual: ${getErrorMessage(error)}`;
      console.error("Falha ao importar um visual.", error);
    }
  }

  async function minimizeWindow() {
    try {
      await getCurrentWindow().minimize();
    } catch (error) {
      showNotice(`Não foi possível minimizar a janela: ${getErrorMessage(error)}`);
      console.error("Não foi possível minimizar a janela.", error);
    }
  }

  async function toggleMaximizeWindow() {
    try {
      await getCurrentWindow().toggleMaximize();
    } catch (error) {
      showNotice(`Não foi possível maximizar a janela: ${getErrorMessage(error)}`);
      console.error("Não foi possível maximizar a janela.", error);
    }
  }

  async function closeWindow() {
    try {
      const currentWindow = getCurrentWindow();
      await currentWindow.setFullscreen(false);
      if (settings.closeToTray) await currentWindow.hide();
      else await currentWindow.close();
    } catch (error) {
      settingsError = `Não foi possível fechar ou ocultar o launcher: ${getErrorMessage(error)}`;
      showNotice(settingsError);
      console.error("Não foi possível fechar a janela.", error);
    }
  }

  function blockContextMenu(event: MouseEvent) {
    event.preventDefault();
  }

  function blockDragStart(event: DragEvent) {
    event.preventDefault();
  }

  async function toggleFullscreen() {
    try {
      const currentWindow = getCurrentWindow();
      await currentWindow.setFullscreen(!(await currentWindow.isFullscreen()));
    } catch (error) {
      showNotice(`Não foi possível alternar a tela cheia: ${getErrorMessage(error)}`);
      console.error("Falha ao alternar a tela cheia do launcher.", error);
    }
  }

  function blockInspectorShortcuts(event: KeyboardEvent) {
    const key = event.key.toLowerCase();
    const opensInspector =
      event.key === "F12" ||
      (event.ctrlKey && event.shiftKey && ["i", "j", "c", "k"].includes(key));

    if (opensInspector) {
      event.preventDefault();
      event.stopPropagation();
    }
    if (event.key === "F11") {
      event.preventDefault();
      void toggleFullscreen();
      return;
    }
    const target = event.target;
    const isEditable =
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLElement && target.isContentEditable);
    if ((event.ctrlKey || event.metaKey) && key === "a" && !isEditable) {
      event.preventDefault();
      event.stopPropagation();
    }
    if (event.key === "Escape") {
      if (externalLinkDialogOpen) {
        externalLinkDialogOpen = false;
        return;
      }
      if (exploreVersionMenuOpen) {
        exploreVersionMenuOpen = false;
        return;
      }
      if (serverPendingDeletion) {
        cancelServerDeletion();
        return;
      }
      if (addServerOpen) {
        closeServerForm();
        return;
      }
      if (lockerImportOpen) {
        closeLockerImport();
        return;
      }
      if (instanceConfigOpen) {
        instanceConfigOpen = false;
        return;
      }
      if (instanceCreatorOpen) {
        instanceCreatorOpen = false;
        return;
      }
      if (groupCreatorOpen) {
        groupCreatorOpen = false;
        return;
      }
      if (itemContextMenu) {
        itemContextMenu = null;
        return;
      }
      if (itemEditor) {
        closeItemEditor();
        return;
      }
      if (itemPendingDeletion) {
        cancelItemDeletion();
        return;
      }
      if (accountPendingDeletion) {
        closeAccountDeletion();
        return;
      }
      if (accountModalOpen) {
        closeAccountModal();
        return;
      }
      if (projectAction) {
        closeProjectAction();
        return;
      }
      if (notificationsOpen) {
        notificationsOpen = false;
        return;
      }
      if (profileMenuOpen) {
        profileMenuOpen = false;
        return;
      }
      if (activeColorPicker) {
        closeColorPicker();
        return;
      }
      if (exploreSelectedProject) {
        exploreSelectedProject = null;
        return;
      }
      if (settingsModalOpen) closeSettingsModal();
    }
  }

  const navItems: { id: Page; label: string; icon: "home" | "instanceStack" | "instances" | "locker" }[] = [
    { id: "home", label: "Início", icon: "home" },
    { id: "explore", label: "Explorar", icon: "instances" },
    { id: "instances", label: "Instâncias", icon: "instanceStack" },
    { id: "locker", label: "Locker", icon: "locker" },
  ];

  const exploreCategories: { id: ExploreCategory; label: string }[] = [
    { id: "modpack", label: "Modpacks" },
    { id: "mod", label: "Mods" },
    { id: "resourcepack", label: "Resource packs" },
    { id: "datapack", label: "Data packs" },
    { id: "shader", label: "Shaders" },
  ];
  const exploreFacetOptions = [
    { id: "adventure", label: "Aventura" },
    { id: "optimization", label: "Otimização" },
    { id: "technology", label: "Tecnologia" },
    { id: "magic", label: "Magia" },
    { id: "utility", label: "Utilidade" },
    { id: "worldgen", label: "Geração de mundo" },
    { id: "decoration", label: "Decoração" },
    { id: "combat", label: "Combate" },
    { id: "food", label: "Comida" },
  ];

  const defaultInstances: LauncherInstance[] = [
    {
      name: "For PvP",
      version: "Fabric 1.21.11",
      style: "blue",
      tags: ["PvP", "Fabric"],
      lastPlayed: "Hoje",
      lastPlayedRank: 2,
      worlds: [
        { name: "Sobrevivência", lastPlayed: "Ontem" },
        { name: "Ilha do céu", lastPlayed: "Há 3 dias" },
      ],
      servers: [],
    },
    {
      name: "Legacy",
      version: "Forge 1.8.9",
      style: "purple",
      tags: ["Legacy", "Forge"],
      lastPlayed: "Há 2 semanas",
      lastPlayedRank: 1,
      worlds: [{ name: "Mundo antigo", lastPlayed: "Há 2 semanas" }],
      servers: [],
    },
  ];
  let instances: LauncherInstance[] = [...defaultInstances];

  let outfits: LockerOutfit[] = [
    { name: "Thxago", style: "classic", category: "Skins", favorite: true, tags: [] },
    { name: "Vicsoni", style: "classic", category: "Skins", favorite: false, tags: [] },
  ];

  const instanceTags = ["PvP", "Fabric", "Legacy", "Forge"];
  const lockerCategories = [
    { name: "Skins", icon: "skins" },
    { name: "Capas", icon: "capes" },
    { name: "Chapéus", icon: "hats" },
    { name: "Asas", icon: "wings" },
    { name: "Pets", icon: "pets" },
    { name: "Looks", icon: "looks" },
  ] as const;

  const settingsGroups = [
    {
      label: "EXIBIÇÃO",
      items: [
        { id: "appearance", label: "Aparência", icon: "looks" },
        { id: "language", label: "Idioma", icon: "language" },
      ],
    },
    {
      label: "COMPORTAMENTO",
      items: [
        { id: "launcher", label: "Launcher", icon: "settings" },
        { id: "notifications", label: "Notificações", icon: "notifications" },
        { id: "discord", label: "Discord", icon: "discord" },
        { id: "updates", label: "Atualizações", icon: "updates" },
      ],
    },
    {
      label: "PADRÕES DOS PERFIS",
      items: [
        { id: "game-memory", label: "Jogo e memória", icon: "memory" },
        { id: "game-window", label: "Janela do jogo", icon: "window" },
      ],
    },
    {
      label: "SISTEMA",
      items: [
        { id: "resources", label: "Recursos", icon: "resources" },
        { id: "about", label: "Sobre", icon: "info" },
      ],
    },
  ] as const;
  const settingsMetadata: Record<SettingsSection, { title: string }> = {
    appearance: { title: "Aparência" },
    language: { title: "Idioma" },
    launcher: { title: "Launcher" },
    notifications: { title: "Notificações" },
    discord: { title: "Discord" },
    updates: { title: "Atualizações" },
    "game-memory": { title: "Jogo e memória" },
    "game-window": { title: "Janela do jogo" },
    resources: { title: "Recursos" },
    about: { title: "Sobre" },
  };

  let filteredInstances = instances;
  let filteredOutfits = outfits;
  let recentServers: { name: string; address: string; instanceName: string; theme: string; rank: number }[] = [];
  let outfitTags: string[] = [];
  let selectedInstance = instances[0];
  let selectedOutfit: LockerOutfit;
  $: filteredInstances = instances
    .filter((instance) => instance.name.toLowerCase().includes(instanceQuery.trim().toLowerCase()))
    .filter((instance) => !instanceTagFilter || instance.tags.includes(instanceTagFilter))
    .sort((left, right) => {
      if (instanceSort === "recent") return right.lastPlayedRank - left.lastPlayedRank;
      return instanceSort === "name"
        ? left.name.localeCompare(right.name)
        : left.version.localeCompare(right.version);
    });
  $: filteredOutfits = outfits.filter(
    (outfit) =>
      (outfit.category === lockerCategory ||
        (lockerCategory === "Looks" && savedLookNames.includes(outfit.name))) &&
      outfit.name.toLowerCase().includes(lockerQuery.trim().toLowerCase()) &&
      (!lockerTagFilter || outfit.tags.includes(lockerTagFilter)) &&
      (!lockerFavoritesOnly || outfit.favorite),
  );
  $: recentServers = instances
    .flatMap((instance) =>
      instance.servers
        .map((server) => ({ ...server, instanceName: instance.name, theme: "hypixel", rank: instance.lastPlayedRank })),
    )
    .sort((left, right) => right.rank - left.rank)
    .filter((server, index, list) =>
      list.findIndex((entry) => entry.address.toLowerCase() === server.address.toLowerCase()) === index,
    )
    .slice(0, 4);
  $: selectedOutfit = outfits.find((outfit) => outfit.name === selectedOutfitName) ?? {
    name: selectedOutfitName,
    style: "classic",
    category: lockerCategory,
    favorite: false,
    tags: [],
  };
  $: appliedOutfit = outfits.find((outfit) => outfit.name === appliedOutfitName);
  $: appliedSkinSource =
    appliedOutfit?.imagePath && appliedOutfit.category === "Skins"
      ? getOutfitSkinSource(appliedOutfit)
      : `https://mc-heads.net/skin/${encodeURIComponent(appliedOutfit?.category === "Skins" ? appliedOutfit.name : activeAccount?.username ?? "Steve")}`;
  $: appliedSkinModel = appliedOutfit?.style === "slim" ? "slim" : "default";
  $: outfitTags = [...new Set(outfits.flatMap((outfit) => outfit.tags))].sort();
  $: selectedInstance =
    instances.find((instance) => instance.name === selectedInstanceName) ??
    filteredInstances[0] ??
    instances[0];
  const appearanceControls: { key: AppearanceKey; label: string; description: string }[] = [
    { key: "background", label: "Fundo principal", description: "Plano de fundo da janela" },
    { key: "sidebar", label: "Barra lateral", description: "Navegação e área lateral" },
    { key: "topbar", label: "Barra superior", description: "Cabeçalho do launcher" },
    { key: "outline", label: "Contornos", description: "Bordas e divisórias" },
    { key: "accent", label: "Cor de destaque", description: "Seleções, abas e ações secundárias" },
    { key: "button", label: "Botões principais", description: "Ações primárias, como Jogar" },
    { key: "panel", label: "Painéis e cartões", description: "Superfícies de conteúdo" },
    { key: "input", label: "Campos de texto", description: "Fundo de caixas e campos" },
    { key: "text", label: "Texto primário", description: "Títulos e conteúdo principal" },
    { key: "disabledText", label: "Texto desabilitado", description: "Opções indisponíveis" },
  ];

</script>

<svelte:window
  oncontextmenu={blockContextMenu}
  onkeydown={blockInspectorShortcuts}
  onauxclick={handleMouseNavigation}
  onpointerdown={recordFloatingMenuPointerDown}
  ondragstart={blockDragStart}
  onclick={closeFloatingMenusOnOutsideClick}
/>

<svelte:head>
  <title>Starply — Launcher</title>
  <meta
    name="description"
    content="Prévia visual da interface do launcher Starply."
  />
</svelte:head>

<div class="app-shell" style={appearanceStyle}>
  {#if startupLoading}
    <div class="startup-splash" role="status" aria-live="polite">
      <img src={appIcon} alt="" />
      <strong>STARPLY</strong>
      <span>Preparando seu launcher...</span>
      <i aria-hidden="true"></i>
    </div>
  {/if}
  {#if launcherLocked && !accountModalOpen}
    <div class="account-gate-loading" role="status">Verificando se há uma conta disponível...</div>
  {/if}
  <header class="topbar" inert={launcherLocked}>
    <div class="brand" aria-label="Starply">
      <img class="brand-mark" src={appIcon} alt="" />
      <span>STARPLY</span>
    </div>
    <div class="topbar-spacer" data-tauri-drag-region></div>
    <div class="notification-area">
      <button
        class="notification-button"
        type="button"
        aria-label={unreadMessagesCount === 0 ? "Notificações" : `Notificações, ${unreadMessagesCount} mensagens não lidas`}
        aria-haspopup="dialog"
        aria-expanded={notificationsOpen}
        title="Notificações"
        onclick={toggleNotifications}
      >
        <Icon name="notifications" />
        {#if unreadMessagesCount > 0 || projectActionBusy || launchPendingName}
          <span
            class:notification-dot={settings.notificationBadgeStyle === "dot" || (unreadMessagesCount === 0 && (projectActionBusy || !!launchPendingName))}
            class:notification-badge-pulse={projectActionBusy || !!launchPendingName}
            class="notification-badge"
          >
            {#if settings.notificationBadgeStyle === "count" && unreadMessagesCount > 0}{unreadMessagesCount}{/if}
          </span>
        {/if}
      </button>
      {#if notificationsOpen}
        <dialog open class="notifications-menu" aria-label="Notificações" transition:fly={{ y: -6, duration: 180, easing: cubicOut }}>
          <header class="notifications-heading">
            <div><p class="eyebrow">CENTRAL DO STARPLY</p><h2>Notificações</h2></div>
            <div class="notifications-heading-actions">
              <span>{unreadNotificationsCount}</span>
              <button class="mark-notifications-read" type="button" aria-label="Marcar todas como lidas" title="Marcar todas como lidas" disabled={unreadNotificationsCount === 0} onclick={markAllNotificationsRead}>
                <Icon name="applied" />
              </button>
            </div>
          </header>
          <section class="notification-group">
            <button class="notification-group-heading" type="button" aria-expanded={activityExpanded} onclick={() => toggleNotificationGroup("activity")}>
              <span class:expanded={activityExpanded} class="group-chevron"></span><strong>Atividade</strong><small>{activityNotifications.filter((item) => !item.read).length}</small>
            </button>
            <div class="notification-group-items" transition:slide={{ duration: 180, easing: cubicOut }}>
              {#each (activityExpanded ? activityNotifications : activityNotifications.slice(0, 1)) as notification (notification.id)}
                <article class:unread={!notification.read} class="notification-item">
                  <span class="notification-marker"><Icon name="notifications" /></span>
                  <div><strong>{notification.title}</strong><small>{notification.message}</small></div>
                  <button class="mark-notifications-read" type="button" aria-label="Marcar esta atividade como lida" disabled={notification.read} onclick={() => markNotificationRead("activity", notification.id)}><Icon name="applied" /></button>
                </article>
              {:else}
                <p class="notification-empty">Nenhuma atividade no momento.</p>
              {/each}
            </div>
          </section>
          <section class="notification-group">
            <button class="notification-group-heading" type="button" aria-expanded={messagesExpanded} onclick={() => toggleNotificationGroup("message")}>
              <span class:expanded={messagesExpanded} class="group-chevron"></span><strong>Mensagens</strong><small>{messageNotifications.filter((item) => !item.read).length}</small>
            </button>
            <div class="notification-group-items" transition:slide={{ duration: 180, easing: cubicOut }}>
              {#each (messagesExpanded ? messageNotifications : messageNotifications.slice(0, 1)) as notification (notification.id)}
                <article class:unread={!notification.read} class="notification-item">
                  <span class="notification-marker"><Icon name="notifications" /></span>
                  <div><strong>{notification.title}</strong><small>{notification.message}</small></div>
                  <button class="mark-notifications-read" type="button" aria-label="Marcar esta mensagem como lida" disabled={notification.read} onclick={() => markNotificationRead("message", notification.id)}><Icon name="applied" /></button>
                </article>
              {:else}
                <p class="notification-empty">Nenhuma mensagem nova.</p>
              {/each}
            </div>
          </section>
        </dialog>
      {/if}
    </div>
    <div class="profile-area">
      <button
        class="profile-chip"
        type="button"
        aria-label={activeAccount ? `Conta ativa: ${activeAccount.username}` : "Contas"}
        aria-haspopup="menu"
        aria-expanded={profileMenuOpen}
        onclick={() => {
          profileMenuOpen = !profileMenuOpen;
          notificationsOpen = false;
        }}
      >
        <span class="profile-face">{activeAccount?.username.slice(0, 1).toUpperCase() ?? "?"}</span>
        <span>{activeAccount?.username ?? (accountStateLoaded ? "Sem conta" : "Carregando")}</span>
        <span class="chevron" aria-hidden="true"></span>
      </button>
      {#if profileMenuOpen}
        <div class="profile-menu" role="menu" transition:fly={{ y: -6, duration: 180, easing: cubicOut }}>
          <p class="profile-menu-heading">CONTAS OFFLINE</p>
          {#each accountState.accounts as account (account.uuid)}
            <div class="account-menu-row">
              <button
                class:account-active={activeAccount?.uuid === account.uuid}
                class="account-select"
                type="button"
                role="menuitem"
                onclick={() => activateAccount(account.uuid)}
              >
                <span class="account-avatar">{account.username.slice(0, 1).toUpperCase()}</span>
                <span class="account-summary"><strong>{account.username}</strong><small>{account.accountType === "microsoft" ? "Microsoft" : "Offline"}</small></span>
                {#if activeAccount?.uuid === account.uuid}<Icon name="applied" />{/if}
              </button>
              <button
                  class="account-remove"
                  type="button"
                  aria-label={`Remover conta ${account.username}`}
                  title={`Remover ${account.username}`}
                  onclick={() => requestAccountDeletion(account)}
                >
                  <Icon name="removeAccount" />
              </button>
            </div>
          {/each}
          {#if accountError}<p class="account-error" role="alert">{accountError}</p>{/if}
          <button class="add-account-button" type="button" onclick={openAccountModal}>
            <Icon name="addAccount" /> Adicionar conta
          </button>
        </div>
      {/if}
    </div>
    <div class="window-controls">
      <button class="window-control" type="button" aria-label="Minimizar" title="Minimizar" onclick={minimizeWindow}>
        <Icon name="minimize" />
      </button>
      <button class="window-control" type="button" aria-label="Maximizar ou restaurar" title="Maximizar ou restaurar" onclick={toggleMaximizeWindow}>
        <Icon name="maximize" />
      </button>
      <button class="window-control close-control" type="button" aria-label="Fechar" title="Fechar" onclick={closeWindow}>
        <Icon name="close" />
      </button>
    </div>
  </header>

  {#if itemContextMenu}
    <div
      class="item-context-menu"
      role="menu"
      aria-label={`Ações para ${itemContextMenu.name}`}
      style={`left:${itemContextMenu.x}px;top:${itemContextMenu.y}px`}
      transition:fade={{ duration: 130, easing: cubicOut }}
    >
      <p class="item-context-title">{itemContextMenu.name}</p>
      <button type="button" role="menuitem" onclick={editItemFromContext}><Icon name="edit" />Editar</button>
      <button class="context-danger" type="button" role="menuitem" onclick={requestItemDeletionFromContext}><Icon name="removeAccount" />Excluir</button>
    </div>
  {/if}

  {#if itemEditor}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) closeItemEditor();
    }}>
      <dialog class="confirmation-modal item-editor-modal" open aria-modal="true" aria-labelledby="edit-item-title" transition:fly={{ y: 12, duration: 200, easing: cubicOut }}>
        <p class="eyebrow">EDITAR {itemEditor.kind === "instance" ? "INSTÂNCIA" : "VISUAL"}</p>
        <h2 id="edit-item-title">Editar {itemEditor.kind === "instance" ? "instância" : "visual"}</h2>
        <form class="item-editor-form" onsubmit={saveItemEdit}>
          <label for="item-name">Nome</label>
          <input id="item-name" type="text" bind:value={itemNameDraft} maxlength="40" autocomplete="off" oninput={() => (itemActionError = "")} />
          {#if itemActionError}<p class="account-error" role="alert">{itemActionError}</p>{/if}
          <div class="confirmation-actions">
            <button class="button button-dark" type="button" onclick={closeItemEditor}>Cancelar</button>
            <button class="button button-purple" type="submit">Salvar</button>
          </div>
        </form>
      </dialog>
    </div>
  {/if}

  {#if itemPendingDeletion}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) cancelItemDeletion();
    }}>
      <dialog class="confirmation-modal" open aria-modal="true" aria-labelledby="delete-item-title" transition:fly={{ y: 12, duration: 200, easing: cubicOut }}>
        <div class="confirmation-icon"><Icon name="removeAccount" /></div>
        <p class="eyebrow">EXCLUIR {itemPendingDeletion.kind === "instance" ? "INSTÂNCIA" : "VISUAL"}</p>
        <h2 id="delete-item-title">Excluir {itemPendingDeletion.name}?</h2>
        <p class="confirmation-copy">Esta ação não pode ser desfeita.</p>
        {#if itemActionError}<p class="account-error" role="alert">{itemActionError}</p>{/if}
        <div class="confirmation-actions">
          <button class="button button-dark" type="button" onclick={cancelItemDeletion}>Cancelar</button>
          <button class="button button-danger" type="button" onclick={confirmItemDeletion}>Excluir</button>
        </div>
      </dialog>
    </div>
  {/if}

  {#if serverPendingDeletion}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) cancelServerDeletion();
    }}>
      <dialog class="confirmation-modal" open aria-modal="true" aria-labelledby="delete-server-title">
        <div class="confirmation-icon"><Icon name="removeAccount" /></div>
        <p class="eyebrow">EXCLUIR SERVIDOR</p>
        <h2 id="delete-server-title">Excluir {serverPendingDeletion.name}?</h2>
        <p class="confirmation-copy">O servidor será removido da instância {serverPendingDeletion.instanceName}.</p>
        <div class="confirmation-actions">
          <button class="button button-dark" type="button" disabled={serverBusy} onclick={cancelServerDeletion}>Cancelar</button>
          <button class="button button-danger" type="button" disabled={serverBusy} onclick={() => void deleteServerFromContext()}>{serverBusy ? "Excluindo..." : "Excluir"}</button>
        </div>
      </dialog>
    </div>
  {/if}

  {#if externalLinkDialogOpen}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) externalLinkDialogOpen = false;
    }}>
      <dialog class="confirmation-modal external-link-modal" open aria-modal="true" aria-labelledby="external-link-title">
        <p class="eyebrow">LINK EXTERNO</p>
        <h2 id="external-link-title">Deseja continuar?</h2>
        <p class="confirmation-copy">Este link será aberto no navegador padrão do seu computador.</p>
        <div class="external-link-preview">{externalLinkUrl}</div>
        <div class="confirmation-actions">
          <button class="button button-dark" type="button" onclick={() => (externalLinkDialogOpen = false)}>Cancelar</button>
          <button class="button button-soft" type="button" onclick={() => void copyExternalLink()}>Copiar link</button>
          <button class="button button-purple" type="button" onclick={() => void continueToExternalLink()}>Continuar</button>
        </div>
      </dialog>
    </div>
  {/if}

  {#if accountPendingDeletion}
    <div
      class="confirm-modal-backdrop"
      role="presentation"
      transition:fade={{ duration: 180, easing: cubicOut }}
      onclick={(event) => {
        if (event.target === event.currentTarget) closeAccountDeletion();
      }}
    >
      <dialog class="confirmation-modal" open aria-modal="true" aria-labelledby="delete-account-title" transition:fly={{ y: 12, duration: 200, easing: cubicOut }}>
        <div class="confirmation-icon"><Icon name="removeAccount" /></div>
        <p class="eyebrow">EXCLUIR CONTA</p>
        <h2 id="delete-account-title">Remover {accountPendingDeletion.username}?</h2>
        <p class="confirmation-copy">A conta será removida deste launcher. Esta ação não pode ser desfeita.</p>
        {#if accountError}<p class="account-error" role="alert">{accountError}</p>{/if}
        <div class="confirmation-actions">
          <button class="button button-dark" type="button" disabled={deletingAccount} onclick={closeAccountDeletion}>Cancelar</button>
          <button class="button button-danger" type="button" disabled={deletingAccount} onclick={confirmAccountDeletion}>
            {deletingAccount ? "Removendo..." : "Excluir conta"}
          </button>
        </div>
      </dialog>
    </div>
  {/if}

  {#if accountModalOpen}
    <div
      class="account-modal-backdrop"
      role="presentation"
      transition:fade={{ duration: 180, easing: cubicOut }}
      onclick={(event) => {
        if (event.target === event.currentTarget) closeAccountModal();
      }}
    >
      <dialog
        open
        class="account-modal"
        aria-modal="true"
        aria-labelledby="account-modal-title"
        transition:fly={{ y: 12, duration: 200, easing: cubicOut }}
      >
        <div class="account-modal-heading">
          <div>
            <p class="eyebrow">{accountModalFirstRun ? "BEM-VINDO AO STARPLY" : "GERENCIAR PERFIL"}</p>
            <h2 id="account-modal-title">Adicionar conta</h2>
          </div>
          {#if !accountModalFirstRun}
            <button class="modal-close" type="button" aria-label="Fechar" onclick={closeAccountModal}>
              <Icon name="close" />
            </button>
          {/if}
        </div>
        <p class="account-modal-copy">
          {accountProvider === "microsoft"
            ? "Entre com a conta Microsoft que possui Minecraft: Java Edition."
            : accountModalFirstRun
              ? "Crie uma conta offline ou entre com sua conta original de Minecraft."
              : "Escolha como deseja adicionar uma conta."}
        </p>
        <div class="account-provider-options">
          <button class:selected={accountProvider === "offline"} class="provider-option" type="button" onclick={() => void selectAccountProvider("offline")}>
            <Icon name="accountOffline" />
            <span>Conta offline</span>
            {#if accountProvider === "offline"}<span class="provider-check"><Icon name="applied" /></span>{/if}
          </button>
          <button class:selected={accountProvider === "microsoft"} class="provider-option microsoft-option" type="button" onclick={() => void selectAccountProvider("microsoft")}>
            <Icon name="microsoft" />
            <span>Microsoft</span>
            {#if accountProvider === "microsoft"}<span class="provider-check"><Icon name="applied" /></span>{/if}
          </button>
        </div>
        {#if accountProvider === "microsoft"}
          <section class="microsoft-login-panel" aria-label="Login Microsoft">
            <p>Entre na sua conta Microsoft na janela do navegador. O Starply nunca recebe sua senha. É necessário configurar um App Registration para o launcher.</p>
            <div class="microsoft-client-id-field">
              <label for="microsoft-client-id">Application (client) ID</label>
              <input
                id="microsoft-client-id"
                type="text"
                bind:value={microsoftClientId}
                disabled={Boolean(microsoftLoginPrompt)}
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                placeholder="00000000-0000-0000-0000-000000000000"
              />
              <p class="field-hint">O registro deve aceitar contas Microsoft pessoais, permitir aplicativo público, incluir XboxLive.signin e usar o redirect local http://localhost.</p>
            </div>
            {#if microsoftLoginPrompt}
              <button class="button button-soft microsoft-open-button" type="button" onclick={() => void openMicrosoftAuthorization()}>Abrir página da Microsoft</button>
              <p class="microsoft-login-status" role="status">{microsoftLoginStatus}</p>
              {#if microsoftLoginError}<p class="account-error" role="alert">{microsoftLoginError}</p>{/if}
              <div class="microsoft-login-actions">
                <button class="button button-dark" type="button" disabled={microsoftLoginBusy} onclick={() => void cancelMicrosoftLogin()}>Cancelar</button>
                {#if microsoftLoginError}
                  <button class="button button-purple" type="button" disabled={microsoftLoginBusy} onclick={() => void beginMicrosoftLogin()}>Reiniciar login</button>
                {/if}
                <button class="button button-green" type="button" disabled={microsoftLoginBusy} onclick={() => void pollMicrosoftLogin()}>{microsoftLoginBusy ? "Verificando..." : "Verificar autorização"}</button>
              </div>
            {:else}
              {#if microsoftLoginError}<p class="account-error" role="alert">{microsoftLoginError}</p>{/if}
              <button class="button button-green microsoft-start-button" type="button" disabled={microsoftLoginBusy} onclick={() => void beginMicrosoftLogin()}>{microsoftLoginBusy ? "Conectando..." : "Entrar com Microsoft"}</button>
            {/if}
          </section>
        {:else}
        <form class="offline-account-form" onsubmit={createOfflineAccount}>
          <label for="offline-username">Nome de usuário</label>
          <input
            id="offline-username"
            type="text"
            bind:value={username}
            oninput={() => {
              usernameErrorVisible = true;
              accountError = "";
            }}
            autocomplete="off"
            autocapitalize="none"
            spellcheck="false"
            placeholder="Ex.: Alex_123"
            aria-invalid={Boolean(usernameValidationError)}
            aria-describedby="offline-username-hint"
          />
          <p id="offline-username-hint" class="field-hint">3 a 16 caracteres: letras, números e underline (_).</p>
          {#if usernameValidationError}
            <p class="field-error" role="alert">{usernameValidationError}</p>
          {/if}
          {#if accountError}
            <p class="account-error" role="alert">{accountError}</p>
            {#if accountState.accounts.length === 0}
              <button class="retry-load-button" type="button" onclick={reloadAccountState}>Tentar carregar novamente</button>
            {/if}
          {/if}
          <button class="button button-green create-account-button" type="submit" disabled={accountBusy || !username.trim() || Boolean(usernameValidationError)}>
            <Icon name="addAccount" /> {accountBusy ? "Salvando..." : "Criar conta offline"}
          </button>
        </form>
        {/if}
      </dialog>
    </div>
  {/if}

  <div class="workspace" inert={launcherLocked}>
    <aside class="sidebar" aria-label="Navegação principal">
      <nav class="nav-list">
        {#each navItems as item}
          <button
            class:active={activePage === item.id}
            class="nav-button"
            type="button"
            aria-label={item.label}
            aria-current={activePage === item.id ? "page" : undefined}
            onclick={() => navigateToPage(item.id)}
          >
            <Icon name={item.icon} />
          </button>
        {/each}
      </nav>
      <button
        class:active={settingsModalOpen}
        class="nav-button settings-button"
        type="button"
        aria-label="Configurações"
        aria-current={settingsModalOpen ? "page" : undefined}
        title="Configurações"
        onclick={openSettingsModal}
      ><Icon name="settings" /></button>
    </aside>

    <main class="main-content">
      {#if activePage === "home"}
        <div class="home-layout" transition:fly={{ y: 8, duration: 200, easing: cubicOut }}>
          <section class="home-primary">
            <div class="hero-panel">
              <div class="hero-copy">
                <h1>Olá, {activeAccount?.username ?? "jogador"}</h1>
                <div class="hero-actions">
                  <button class="button button-green" type="button" onclick={() => void launchInstance(selectedInstance.name)}><Icon name="play" /> Jogar agora</button>
                  <button class="button button-soft" type="button" aria-label="Configurações da instância" title="Configurações da instância" onclick={() => openInstanceConfiguration()}><Icon name="versionSettings" /></button>
                </div>
                <p class="version-note">Minecraft Java · {selectedInstance.version}</p>
              </div>
              <div class="hero-character"><SkinPreview src={appliedSkinSource} model={appliedSkinModel} label="Seu personagem" /></div>
              <div class="hero-orbit orbit-one"></div>
              <div class="hero-orbit orbit-two"></div>
            </div>

            <section class="servers-section">
              <div class="section-heading">
                <div><h2>Servidores recentes <span>›</span></h2></div>
                <button class="button button-dark add-server-button" type="button" onclick={openServerCreator}><Icon name="newInstance" /> Adicionar servidor</button>
              </div>
              <div class="server-grid">
                {#each recentServers as server}
                  <article class="server-card" oncontextmenu={(event) => openServerContextMenu(event, server)}>
                    <div class="server-emblem"><span>{server.name.slice(0, 1).toUpperCase()}</span><img src={`https://api.mcsrvstat.us/icon/${encodeURIComponent(server.address)}`} alt="" loading="lazy" onerror={(event) => (event.currentTarget.hidden = true)} /></div>
                    <div class="server-copy"><h3>{server.name}</h3><span>{server.address}</span></div>
                    <button class="round-play" type="button" aria-label={"Jogar em " + server.name} onclick={() => void joinServer(server.instanceName, server.address)}><Icon name="serverPlay" /></button>
                  </article>
                {:else}
                  <p class="server-empty-note">Os servidores que você adicionar e visitar aparecerão aqui.</p>
                {/each}
              </div>
            </section>
          </section>

          <aside class="home-aside">
            <section class="news-panel">
              <div class="section-heading compact"><h2>Novidades <span>›</span></h2></div>
              <article class="news-card news-one"><span class="news-tag">STARPLY</span><h3>Um novo mundo<br />te espera</h3></article>
              <article class="news-card news-two"><span class="news-tag">COMUNIDADE</span><h3>Jogue com<br />seus amigos</h3></article>
            </section>
            <section class="recent-panel">
              <div class="section-heading compact">
                <h2><button class="recent-heading-link" type="button" onclick={showMostRecentInstances}>Últimas instâncias <span>›</span></button></h2>
              </div>
              {#each instances.slice().sort((left, right) => right.lastPlayedRank - left.lastPlayedRank).slice(0, 3) as instance}
                <div class="recent-instance">
                  <div class="instance-swatch"></div><div><h3>{instance.name}</h3><span>{instance.version}</span></div>
                  <button class="round-play small" type="button" aria-label={"Abrir " + instance.name} onclick={() => showInstance(instance.name)}><Icon name="recentPlay" /></button>
                </div>
              {/each}
            </section>
          </aside>
        </div>
      {:else if activePage === "instances"}
        <div class="page-layout" transition:fly={{ y: 8, duration: 200, easing: cubicOut }}>
          <section class="instances-page">
            <div class="page-heading"><div><h1>Instâncias</h1></div><span class="count-pill">{String(instances.length).padStart(2, "0")} INSTÂNCIAS</span></div>
            <div class="instance-toolbar">
              <label class="search-box"><span>⌕</span><input type="search" autocomplete="off" bind:value={instanceQuery} aria-label="Buscar instâncias" placeholder="Buscar instâncias..." /></label>
              <div class="instance-tools">
                <button class:filter-active={activeInstanceMenu === "tags"} class="icon-button" type="button" aria-label="Etiquetas" aria-expanded={activeInstanceMenu === "tags"} onclick={() => openInstanceMenu("tags")}><Icon name="tags" /></button>
                <button class:filter-active={activeInstanceMenu === "filters"} class="icon-button" type="button" aria-label="Filtros" aria-expanded={activeInstanceMenu === "filters"} onclick={() => openInstanceMenu("filters")}><Icon name="filters" /></button>
                {#if activeInstanceMenu}
                  <div class="toolbar-popover" role="dialog" aria-label={activeInstanceMenu === "tags" ? "Filtrar por etiqueta" : "Ordenar instâncias"} transition:fly={{ y: 6, duration: 180, easing: cubicOut }}>
                    {#if activeInstanceMenu === "tags"}
                      <button class:menu-option-active={!instanceTagFilter} type="button" onclick={() => { instanceTagFilter = null; activeInstanceMenu = null; }}>Todas as etiquetas</button>
                      {#each instanceTags as tag}
                        <button class:menu-option-active={instanceTagFilter === tag} type="button" onclick={() => { instanceTagFilter = tag; activeInstanceMenu = null; }}>{tag}</button>
                      {/each}
                    {:else}
                      <button class:menu-option-active={instanceSort === "name"} type="button" onclick={() => { instanceSort = "name"; activeInstanceMenu = null; }}>Ordenar por nome</button>
                      <button class:menu-option-active={instanceSort === "version"} type="button" onclick={() => { instanceSort = "version"; activeInstanceMenu = null; }}>Ordenar por versão</button>
                      <button class:menu-option-active={instanceSort === "recent"} type="button" onclick={() => { instanceSort = "recent"; activeInstanceMenu = null; }}>Mais recente</button>
                    {/if}
                  </div>
                {/if}
              </div>
              <button class="button button-dark" type="button" onclick={handleGroupButton}><Icon name="group" /> {groupSelectionMode ? (groupSelectedNames.length ? `Criar grupo (${groupSelectedNames.length})` : "Cancelar seleção") : "Selecionar para grupo"}</button>
              <button class="button button-purple" type="button" onclick={openInstanceCreator}><Icon name="newInstance" /> Nova instância</button>
            </div>
            <p class="instance-result-count">{filteredInstances.length} instâncias</p>
            <div class="instance-grid">
              {#each filteredInstances as instance (instance.name)}
                <article class="instance-card" class:instance-selected={selectedInstance.name === instance.name} class:instance-blue={instance.style === "blue"} class:instance-purple={instance.style === "purple"} oncontextmenu={(event) => openItemContextMenu(event, "instance", instance.name)}>
                  <button class="instance-card-hit-area" type="button" aria-label={`Selecionar ${instance.name}`} aria-pressed={selectedInstance.name === instance.name} onclick={() => selectInstance(instance.name)}></button>
                  <div class="instance-art"><span class="instance-monogram">{instance.name === "For PvP" ? "P" : "L"}</span><span class="instance-version">{instance.version}</span></div>
                  <button class="instance-actions-button" type="button" aria-label={`Ações de ${instance.name}`} title="Editar ou excluir" onclick={(event) => openItemActions(event, "instance", instance.name)}><Icon name="settings" /></button>
                  {#if groupSelectionMode}
                    <button class:group-selected={groupSelectedNames.includes(instance.name)} class="group-select-toggle" type="button" aria-label={`${groupSelectedNames.includes(instance.name) ? "Remover" : "Adicionar"} ${instance.name} ${groupSelectedNames.includes(instance.name) ? "do" : "ao"} grupo`} aria-pressed={groupSelectedNames.includes(instance.name)} onclick={() => toggleGroupInstance(instance.name)}><Icon name="applied" /></button>
                  {/if}
                  <div class="instance-card-footer"><div><h2>{instance.name}</h2><p>{instance.version}</p></div><button class="round-play" type="button" aria-label={runtimeByInstance[instance.name]?.status === "running" ? `Parar ${instance.name}` : "Iniciar " + instance.name} onclick={() => void launchInstance(instance.name)}><Icon name={runtimeByInstance[instance.name]?.status === "running" ? "close" : "instancePlay"} /></button></div>
                </article>
              {/each}
            </div>
            {#if filteredInstances.length === 0}<div class="empty-space-note">Nenhuma instância corresponde à busca ou ao filtro.</div>{/if}
          </section>
          <aside class="details-panel">
            <p class="eyebrow">INSTÂNCIA SELECIONADA</p>
            <h2>{selectedInstance.name}</h2>
            <div class="avatar-stage"><SkinPreview src={appliedSkinSource} model={appliedSkinModel} rotatable idleAnimation label="Seu personagem" /><span class="avatar-shadow"></span></div>
            <dl class="stats-list"><div><dt>Versão</dt><dd>{selectedInstance.version}</dd></div><div><dt>Projetos</dt><dd>{selectedInstance.installedProjects?.length ?? 0}</dd></div><div><dt>Última vez</dt><dd>{selectedInstance.lastPlayed}</dd></div></dl>
            <div class="instance-runtime-status" aria-live="polite">
              <span class:runtime-active={runtimeByInstance[selectedInstance.name]?.status === "running"}></span>
              {runtimeByInstance[selectedInstance.name]?.status === "running"
                ? `Em execução · PID ${runtimeByInstance[selectedInstance.name].pid ?? "—"}`
                : runtimeByInstance[selectedInstance.name]?.status === "stopping"
                  ? "Encerrando o processo..."
                : runtimeByInstance[selectedInstance.name]?.status === "preparing"
                  ? "Preparando para iniciar..."
                  : runtimeByInstance[selectedInstance.name]?.status === "crashed"
                    ? `O jogo encerrou com código ${runtimeByInstance[selectedInstance.name].exitCode ?? "desconhecido"}`
                    : runtimeByInstance[selectedInstance.name]?.status === "error"
                      ? "Não foi possível verificar o estado do processo"
                    : "Parada"}
            </div>
            {#if runtimeByInstance[selectedInstance.name]?.status === "preparing" || launchPendingName === selectedInstance.name}
              <div class="instance-loading-track" aria-label="Preparação da instância em andamento"><span></span></div>
            {/if}
            <button class="button button-dark start-button" type="button" onclick={() => openInstanceConfiguration()}><Icon name="settings" /> Configurar instância</button>
            <div class="instance-secondary-actions">
              <button class="button button-soft" type="button" onclick={() => void openInstanceLogs(selectedInstance.name)}><Icon name="resources" /> Ver logs</button>
              <button class="button button-green" type="button" disabled={launchPendingName === selectedInstance.name || runtimeByInstance[selectedInstance.name]?.status === "stopping"} onclick={() => void launchInstance(selectedInstance.name)}>
                <Icon name={runtimeByInstance[selectedInstance.name]?.status === "running" ? "close" : "launch"} />
                {runtimeByInstance[selectedInstance.name]?.status === "running"
                  ? "Parar instância"
                  : runtimeByInstance[selectedInstance.name]?.status === "stopping"
                    ? "Parando..."
                    : runtimeByInstance[selectedInstance.name]?.status === "preparing" || launchPendingName === selectedInstance.name
                    ? "Preparando..."
                    : "Iniciar instância"}
              </button>
            </div>
          </aside>
        </div>
      {:else if activePage === "locker"}
        <div class="page-layout" transition:fly={{ y: 8, duration: 200, easing: cubicOut }}>
          <section class="locker-page">
            <div class="page-heading"><div><h1>Locker</h1></div></div>
            <div class="locker-toolbar">
              <div class="locker-tabs">
                {#each lockerCategories as category}
                  <button class:selected={lockerCategory === category.name} class="locker-tab" type="button" aria-pressed={lockerCategory === category.name} onclick={() => { lockerCategory = category.name; lockerFavoritesOnly = false; }}>
                    <Icon name={category.icon} /> {category.name}
                  </button>
                {/each}
              </div>
              <div class="locker-tools">
                <label class="search-box"><span>⌕</span><input type="search" autocomplete="off" bind:value={lockerQuery} aria-label="Buscar visuais" placeholder="Buscar..." /></label>
                <button class:filter-active={activeLockerMenu === "tags"} class="icon-button" type="button" aria-label="Filtrar por etiqueta" aria-expanded={activeLockerMenu === "tags"} onclick={() => openLockerMenu("tags")}><Icon name="tags" /></button>
                <button class:filter-active={activeLockerMenu === "filters"} class="icon-button" type="button" aria-label="Filtros" aria-expanded={activeLockerMenu === "filters"} onclick={() => openLockerMenu("filters")}><Icon name="filters" /></button>
                {#if activeLockerMenu}
                  <div class="toolbar-popover" role="dialog" aria-label={activeLockerMenu === "tags" ? "Filtrar por etiqueta" : "Filtros de visuais"} transition:fly={{ y: 6, duration: 180, easing: cubicOut }}>
                    {#if activeLockerMenu === "tags"}
                      <button class:menu-option-active={!lockerTagFilter} type="button" onclick={() => { lockerTagFilter = ""; activeLockerMenu = null; }}>Todas as etiquetas</button>
                      {#each outfitTags as tag}
                        <button class:menu-option-active={lockerTagFilter === tag} type="button" onclick={() => { lockerTagFilter = tag; activeLockerMenu = null; }}>{tag}</button>
                      {/each}
                    {:else}
                      <button class:menu-option-active={lockerFavoritesOnly} type="button" onclick={() => { lockerFavoritesOnly = !lockerFavoritesOnly; activeLockerMenu = null; }}>Somente favoritos</button>
                      <button type="button" onclick={() => { lockerQuery = ""; lockerFavoritesOnly = false; lockerTagFilter = ""; activeLockerMenu = null; }}>Limpar filtros</button>
                    {/if}
                  </div>
                {/if}
              </div>
            </div>
            <div class="outfit-grid">
              <button class="outfit-card add-outfit" type="button" aria-label="Adicionar visual" onclick={openLockerImport}><Icon name="addOutfit" /><small>Novo visual</small></button>
              {#each filteredOutfits as outfit (outfit.name)}
                <article class="outfit-card outfit-entry" class:selected={selectedOutfitName === outfit.name} oncontextmenu={(event) => openItemContextMenu(event, "outfit", outfit.name)}>
                  <button class="outfit-select" type="button" aria-pressed={selectedOutfitName === outfit.name} onclick={() => selectOutfit(outfit.name)}>
                    {#if outfit.imagePath && outfit.category === "Skins"}
                      <SkinPreview src={getOutfitSkinSource(outfit)} model={outfit.style === "slim" ? "slim" : "default"} label={`Prévia da skin ${outfit.name}`} />
                    {:else}
                      <img class="mc-player-model outfit-character" src={getOutfitImage(outfit, 120)} alt="" loading="lazy" />
                    {/if}
                    <strong>{outfit.name}</strong>
                    <small>{outfit.tags.join(" · ")}{outfit.tags.length ? " · " : ""}{outfit.style}</small>
                  </button>
                  <button class="favorite-star" type="button" aria-label={outfit.favorite ? `Desfavoritar ${outfit.name}` : `Favoritar ${outfit.name}`} aria-pressed={outfit.favorite} onclick={(event) => toggleOutfitFavorite(outfit.name, event)}><Icon name={outfit.favorite ? "favorite" : "favoriteOff"} /></button>
                </article>
              {/each}
            </div>
            {#if filteredOutfits.length === 0}<div class="empty-space-note">Nenhum visual encontrado nesta categoria.</div>{/if}
          </section>
          <aside class="details-panel locker-details">
            <p class="eyebrow">SEU PERSONAGEM</p><h2>{selectedOutfitName}</h2>
            <div class="avatar-stage locker-avatar-stage">
              {#if selectedOutfit.imagePath && selectedOutfit.category === "Skins"}
                <SkinPreview src={getOutfitSkinSource(selectedOutfit)} model={selectedOutfit.style === "slim" ? "slim" : "default"} rotatable idleAnimation label={`Prévia da skin ${selectedOutfitName}`} />
              {:else}
                <img class="mc-player-model large-character" src={getOutfitImage(selectedOutfit, 180)} alt="" loading="lazy" />
              {/if}
              <span class="avatar-shadow"></span>
            </div>
            <button class="save-button" type="button" aria-pressed={savedLookNames.includes(selectedOutfitName)} onclick={saveSelectedLook}><Icon name="save" /> {savedLookNames.includes(selectedOutfitName) ? "Salvo em Looks" : "Salvar em Looks"}</button>
            <button class="button button-applied" type="button" aria-pressed={appliedOutfitName === selectedOutfitName} onclick={applySelectedOutfit}><Icon name="applied" /> {appliedOutfitName === selectedOutfitName ? "Prévia selecionada" : "Selecionar na prévia"}</button>
          </aside>
        </div>
      {:else if activePage === "explore"}
        <div class="explore-page" transition:fly={{ y: 8, duration: 200, easing: cubicOut }}>
          {#if exploreSelectedProject}
            <section class="explore-detail-page">
              <button class="explore-back-button" type="button" onclick={() => { exploreSelectedProject = null; exploreProjectError = ""; }}>
                <Icon name="recentPlay" /> Voltar aos resultados
              </button>
              {#if exploreProjectLoading}
                <div class="explore-message">Carregando os detalhes do projeto...</div>
              {:else if exploreProjectError}
                <div class="explore-message explore-error" role="alert">
                  <strong>Não foi possível carregar o projeto</strong>
                  <p>{exploreProjectError}</p>
                  <button class="button button-dark" type="button" onclick={() => void openExploreProject(exploreSelectedProject!)}>Tentar novamente</button>
                </div>
              {:else}
                <header class="explore-detail-heading">
                  {#if exploreSelectedProject.icon_url}
                    <img class="explore-detail-icon" src={exploreSelectedProject.icon_url} alt="" />
                  {:else}
                    <span class="explore-detail-icon"><Icon name="instances" /></span>
                  {/if}
                  <div class="explore-detail-title">
                    <p class="eyebrow">{exploreCategories.find((category) => category.id === exploreCategory)?.label} · por {exploreSelectedProject.author}</p>
                    <h1>{exploreSelectedProject.title}</h1>
                    <p>{exploreSelectedProject.description}</p>
                  </div>
                  <div class="explore-detail-actions">
                    <button class="button button-purple" type="button" onclick={() => void openProjectAction(exploreSelectedProject!, "install")}>
                      Adicionar
                    </button>
                  </div>
                </header>
                <div class="explore-detail-meta">
                  <span>{formatCompactCount(exploreSelectedProject.downloads)} downloads</span>
                  <span>{formatCompactCount(exploreSelectedProject.follows)} seguidores</span>
                  <span>{exploreProjectVersions.length} versões</span>
                  {#if exploreSelectedProject.license}<span>Licença: {exploreSelectedProject.license.name}</span>{/if}
                </div>
                <nav class="explore-detail-tabs" aria-label="Conteúdo do projeto">
                  <button class:tab-active={projectDetailTab === "description"} type="button" aria-pressed={projectDetailTab === "description"} onclick={() => (projectDetailTab = "description")}>Descrição</button>
                  <button class:tab-active={projectDetailTab === "gallery"} type="button" aria-pressed={projectDetailTab === "gallery"} onclick={() => (projectDetailTab = "gallery")}>Galeria</button>
                  <button class:tab-active={projectDetailTab === "versions"} type="button" aria-pressed={projectDetailTab === "versions"} onclick={() => (projectDetailTab = "versions")}>Versões</button>
                </nav>
                {#if projectDetailTab === "description"}
                  <section class="explore-description-panel">
                    <div class="project-markdown" role="presentation" onclick={handleProjectMarkdownClick} onkeydown={handleProjectMarkdownKeydown}>
                      {@html renderProjectMarkdown(exploreSelectedProject.body?.trim() || exploreSelectedProject.description)}
                    </div>
                  </section>
                {:else if projectDetailTab === "gallery"}
                  <section class="explore-gallery-panel">
                    {#if exploreSelectedProject.gallery?.length}
                      {#each exploreSelectedProject.gallery as image}
                        <figure>
                          <img src={image.url} alt={image.title || exploreSelectedProject.title} loading="lazy" />
                          {#if image.title || image.description}<figcaption>{image.title || image.description}</figcaption>{/if}
                        </figure>
                      {/each}
                    {:else}
                      <p class="explore-tab-empty">Este projeto não tem imagens na galeria.</p>
                    {/if}
                  </section>
                {:else}
                  <section class="explore-version-panel">
                    <h2>Versões ({filteredExploreProjectVersions.length})</h2>
                    <div class="project-version-filters">
                      <label class="explore-filter-control"><span>Versões de jogo</span><select bind:value={projectVersionGameFilter} aria-label="Filtrar versões por Minecraft">
                        <option value="">Todas</option>
                        {#each [...new Set(exploreProjectVersions.flatMap((version) => version.game_versions))] as gameVersion}
                          <option value={gameVersion}>{gameVersion}</option>
                        {/each}
                      </select></label>
                      <label class="explore-filter-control"><span>Tipo de publicação</span><select bind:value={projectVersionTypeFilter} aria-label="Filtrar por tipo de publicação">
                        <option value="">Todos</option>
                        <option value="release">Lançamento</option>
                        <option value="beta">Beta</option>
                        <option value="alpha">Alfa</option>
                      </select></label>
                    </div>
                    {#each filteredExploreProjectVersions as version (version.id)}
                      <article>
                        <strong>{version.name}</strong>
                        <small>{version.game_versions.join(", ")} · {version.loaders.join(", ") || "Vanilla"} · {version.version_type}</small>
                        <button class="button button-purple" type="button" onclick={() => void addExploreProjectVersion(version)}>Adicionar</button>
                      </article>
                    {:else}
                      <p class="explore-tab-empty">Nenhuma versão corresponde aos filtros.</p>
                    {/each}
                  </section>
                {/if}
              {/if}
            </section>
          {:else}
            <div class="explore-body">
              <div class="explore-main">
                <header class="explore-heading">
                  <div><h1>Explorar</h1></div>
                </header>
                <div class="explore-toolbar">
                  <nav class="explore-categories" aria-label="Tipo de conteúdo">
                    {#each exploreCategories as category}
                      <button
                        class:chosen={exploreCategory === category.id}
                        type="button"
                        aria-pressed={exploreCategory === category.id}
                        onclick={() => setExploreCategory(category.id)}
                      >{category.label}</button>
                    {/each}
                  </nav>
                  <div class="explore-search-row">
                    <label class="search-box"><span>⌕</span><input type="search" autocomplete="off" bind:value={exploreQuery} aria-label={`Buscar ${exploreCategories.find((category) => category.id === exploreCategory)?.label ?? "projetos"}`} placeholder="Buscar projetos..." oninput={scheduleExploreSearch} /></label>
                    <label class="explore-sort-control"><span>Ordenar</span><select aria-label="Ordenar projetos" bind:value={exploreSort} onchange={() => void loadExploreProjects()}>
                      <option value="relevance">Relevância</option>
                      <option value="downloads">Mais baixados</option>
                      <option value="follows">Mais seguidos</option>
                      <option value="newest">Mais recentes</option>
                      <option value="updated">Atualizados</option>
                    </select></label>
                  </div>
                </div>
                <section class="explore-results" aria-label="Resultados do Modrinth" aria-busy={exploreLoading}>
                  <div class="explore-results-heading">
                    <p>{exploreLoading ? "Buscando no Modrinth..." : `${exploreTotalHits.toLocaleString("pt-BR")} projetos`}</p>
                    {#if exploreLoading}<span class="explore-loading-indicator" aria-hidden="true"></span>{/if}
                  </div>
                  {#if exploreError}
                    <div class="explore-message explore-error" role="alert">
                      <strong>Não foi possível carregar o catálogo</strong>
                      <p>{exploreError}</p>
                      <button class="button button-dark" type="button" onclick={() => void loadExploreProjects()}>Tentar novamente</button>
                    </div>
                  {:else if exploreLoading && exploreProjects.length === 0}
                    <div class="explore-message">Carregando projetos...</div>
                  {:else if exploreProjects.length === 0}
                    <div class="explore-message">Nenhum projeto encontrado com esses filtros.</div>
                  {:else}
                    <div class="explore-project-list">
                      {#each exploreProjects as project (project.project_id)}
                        <article class="explore-project-row">
                          <button class="explore-project-open" type="button" aria-label={`Abrir projeto ${project.title}`} onclick={() => void openExploreProject(project)}>
                            {#if project.icon_url}
                              <img class="explore-project-icon" src={project.icon_url} alt="" loading="lazy" />
                            {:else}
                              <span class="explore-project-icon explore-project-placeholder"><Icon name="instances" /></span>
                            {/if}
                            <span class="explore-project-title"><strong>{project.title}</strong><small>por {project.author}</small></span>
                            <p class="explore-project-description">{project.description}</p>
                            <span class="explore-project-meta"><span>{formatCompactCount(project.downloads)} downloads</span><span>{project.versions.length} versões</span></span>
                          </button>
                          <div class="explore-project-actions">
                            <button class="button button-purple" type="button" onclick={() => void openProjectAction(project, "install")}>
                              Adicionar
                            </button>
                          </div>
                        </article>
                      {/each}
                    </div>
                    {#if exploreOffset < exploreTotalHits}
                      <div class="explore-more-row">
                        <button class="button button-dark" type="button" disabled={exploreLoading} onclick={() => void loadExploreProjects(true)}>
                          {exploreLoading ? "Carregando..." : "Carregar mais projetos"}
                        </button>
                      </div>
                    {/if}
                  {/if}
                </section>
              </div>
              <aside class="explore-filters" aria-label="Filtros de projetos">
                <p class="eyebrow">REFINAR RESULTADOS</p>
                <h2>Filtros</h2>
                <label class="explore-filter-control"><span>Categoria</span><select aria-label="Filtrar por categoria" bind:value={exploreFacet} onchange={() => void loadExploreProjects()}>
                  <option value="">Todas</option>
                  {#each exploreFacetOptions as facet}
                    <option value={facet.id}>{facet.label}</option>
                  {/each}
                </select></label>
                <label class="explore-filter-control"><span>Carregador</span><select aria-label="Filtrar por carregador" bind:value={exploreLoader} onchange={() => void loadExploreProjects()}>
                  <option value="">Todos</option>
                  <option value="fabric">Fabric</option>
                  <option value="forge">Forge</option>
                  <option value="neoforge">NeoForge</option>
                  <option value="quilt">Quilt</option>
                </select></label>
                <div class="explore-filter-control">
                  <span>Versão do Minecraft</span>
                  <div class="explore-version-select">
                    <button class="explore-version-trigger" type="button" aria-label="Filtrar por versão" aria-haspopup="listbox" aria-expanded={exploreVersionMenuOpen} onclick={() => (exploreVersionMenuOpen = !exploreVersionMenuOpen)}>
                      <span>{exploreVersion || "Todas"}</span><span class="explore-version-chevron" aria-hidden="true"></span>
                    </button>
                    {#if exploreVersionMenuOpen}
                      <div class="explore-version-menu" role="listbox" aria-label="Versões do Minecraft">
                        <button class:menu-option-active={!exploreVersion} type="button" role="option" aria-selected={!exploreVersion} onclick={() => { exploreVersion = ""; exploreVersionMenuOpen = false; void loadExploreProjects(); }}>Todas</button>
                        {#each availableMinecraftVersions as gameVersion}
                          <button class:menu-option-active={exploreVersion === gameVersion} type="button" role="option" aria-selected={exploreVersion === gameVersion} onclick={() => { exploreVersion = gameVersion; exploreVersionMenuOpen = false; void loadExploreProjects(); }}>{gameVersion}</button>
                        {/each}
                      </div>
                    {/if}
                  </div>
                </div>
                <button class="explore-clear-filters" type="button" onclick={() => {
                  exploreFacet = "";
                  exploreLoader = "";
                  exploreVersion = "";
                  exploreSort = "relevance";
                  void loadExploreProjects();
                }}>Limpar filtros</button>
                <p class="explore-attribution">Resultados fornecidos pela API pública do Modrinth.</p>
              </aside>
            </div>
          {/if}
        </div>
      {/if}
    </main>
  </div>

  {#if instanceConfigOpen}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) instanceConfigOpen = false;
    }}>
      <dialog class="confirmation-modal item-editor-modal" open aria-modal="true" aria-labelledby="instance-config-title">
        <h2 id="instance-config-title">{instanceConfigName}</h2>
        <form class="item-editor-form instance-config-form" onsubmit={saveInstanceConfiguration}>
          <label for="instance-memory">Memória máxima (GB)
            <input id="instance-memory" type="number" min="2" max="16" step="1" bind:value={instanceConfigMemory} />
          </label>
          <p class="instance-config-section">RESOLUÇÃO DA JANELA</p>
          <div class="instance-resolution-fields">
            <label for="instance-width">Largura
              <input id="instance-width" type="number" min="320" max="7680" step="1" bind:value={instanceConfigWidth} />
            </label>
            <label for="instance-height">Altura
              <input id="instance-height" type="number" min="240" max="4320" step="1" bind:value={instanceConfigHeight} />
            </label>
          </div>
          <div class="instance-content-folders">
            <button class="button button-dark" type="button" onclick={() => void openInstanceContentFolder("mods")}>Abrir pasta de mods</button>
            <button class="button button-dark" type="button" onclick={() => void openInstanceContentFolder("resourcepacks")}>Abrir resource packs</button>
            <button class="button button-dark" type="button" onclick={() => { instanceConfigOpen = false; exploreCategory = "modpack"; navigateToPage("explore"); }}>Adicionar conteúdo do Modrinth</button>
          </div>
          <div class="confirmation-actions">
            <button class="button button-dark" type="button" onclick={() => (instanceConfigOpen = false)}>Cancelar</button>
            <button class="button button-purple" type="submit">Salvar configurações</button>
          </div>
        </form>
      </dialog>
    </div>
  {/if}

  {#if logsInstanceName}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) logsInstanceName = "";
    }}>
      <dialog class="confirmation-modal logs-modal" open aria-modal="true" aria-labelledby="instance-logs-title">
        <header class="logs-heading">
          <div><p class="eyebrow">SAÍDA DO PROCESSO</p><h2 id="instance-logs-title">Logs · {logsInstanceName}</h2></div>
          <button class="modal-close" type="button" aria-label="Fechar logs" onclick={() => (logsInstanceName = "")}><Icon name="close" /></button>
        </header>
        <pre class="instance-log-output" aria-live="polite">{runtimeByInstance[logsInstanceName]?.logs.join("\n") || "Nenhum log disponível. Inicie o jogo para acompanhar a saída."}</pre>
        <div class="confirmation-actions"><button class="button button-dark" type="button" onclick={() => void openInstanceLogs(logsInstanceName)}>Atualizar</button><button class="button button-purple" type="button" onclick={() => (logsInstanceName = "")}>Fechar</button></div>
      </dialog>
    </div>
  {/if}

  {#if addServerOpen}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) addServerOpen = false;
    }}>
      <dialog class="confirmation-modal item-editor-modal" open aria-modal="true" aria-labelledby="add-server-title">
        <h2 id="add-server-title">{serverEditTarget ? "Editar servidor" : "Adicionar servidor"}</h2>
        <form class="item-editor-form" onsubmit={saveServer}>
          <label for="server-name">Nome</label>
          <input id="server-name" type="text" maxlength="40" autocomplete="off" spellcheck="false" bind:value={newServerName} oninput={() => (serverFormError = "")} />
          <label for="server-address">Endereço (domínio ou IP)</label>
          <input id="server-address" type="text" maxlength="253" autocomplete="off" spellcheck="false" bind:value={newServerAddress} oninput={() => (serverFormError = "")} placeholder="play.exemplo.net" />
          {#if serverFormError}<p class="account-error" role="alert">{serverFormError}</p>{/if}
          <div class="confirmation-actions">
            <button class="button button-dark" type="button" onclick={closeServerForm}>Cancelar</button>
            <button class="button button-purple" type="submit">{serverEditTarget ? "Salvar alterações" : "Salvar servidor"}</button>
          </div>
        </form>
      </dialog>
    </div>
  {/if}

  {#if lockerImportOpen}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) lockerImportOpen = false;
    }}>
      <dialog class="confirmation-modal item-editor-modal" open aria-modal="true" aria-labelledby="locker-import-title">
        <p class="eyebrow">NOVO VISUAL</p>
        <h2 id="locker-import-title">Adicionar ao Locker</h2>
        <form class="item-editor-form locker-import-form" onsubmit={saveLockerAsset}>
          <label for="outfit-name">Nome</label>
          <input id="outfit-name" type="text" maxlength="40" autocomplete="off" bind:value={newOutfitName} oninput={() => (outfitImportError = "")} />
          <label for="outfit-tags">Etiquetas (separadas por vírgula)</label>
          <input id="outfit-tags" type="text" maxlength="120" autocomplete="off" bind:value={newOutfitTags} placeholder="PvP, casual..." />
          <label for="outfit-type">Modelo da skin</label>
          <select id="outfit-type" bind:value={newOutfitType}>
            <option value="classic">Classic</option>
            <option value="slim">Slim</option>
          </select>
          <label class="button button-dark outfit-file-picker" for="outfit-file">Selecionar imagem</label>
          <input bind:this={lockerFileInput} id="outfit-file" class="hidden-file-input" type="file" accept={lockerCategory === "Skins" ? "image/png" : "image/png,image/jpeg,image/webp"} onchange={selectLockerFile} />
          <p class="field-hint">{selectedLockerFile?.name ?? (lockerCategory === "Skins" ? "PNG 64×64 ou 64×32" : "PNG, JPEG ou WebP")}</p>
          {#if outfitImportError}<p class="account-error" role="alert">{outfitImportError}</p>{/if}
          <div class="confirmation-actions">
            <button class="button button-dark" type="button" disabled={outfitImportBusy} onclick={closeLockerImport}>Cancelar</button>
            <button class="button button-purple" type="submit" disabled={outfitImportBusy || !newOutfitName.trim() || !selectedLockerFile}>{outfitImportBusy ? "Salvando..." : "Salvar visual"}</button>
          </div>
        </form>
      </dialog>
    </div>
  {/if}

  {#if instanceCreatorOpen}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) instanceCreatorOpen = false;
    }}>
      <dialog class="confirmation-modal item-editor-modal" open aria-modal="true" aria-labelledby="create-instance-title" transition:fly={{ y: 12, duration: 200, easing: cubicOut }}>
        <p class="eyebrow">NOVA INSTÂNCIA</p>
        <h2 id="create-instance-title">Criar instância</h2>
        <form class="item-editor-form" onsubmit={createStandaloneInstance}>
          <label for="instance-name">Nome</label>
          <input id="instance-name" type="text" maxlength="40" bind:value={newStandaloneInstanceName} autocomplete="off" />
          <label for="instance-minecraft-version">Versão do Minecraft</label>
          <select id="instance-minecraft-version" bind:value={newStandaloneMinecraftVersion}>
            <option value="1.21.11">1.21.11</option>
            <option value="1.21.10">1.21.10</option>
            <option value="1.21.1">1.21.1</option>
            <option value="1.20.1">1.20.1</option>
            <option value="1.20.6">1.20.6</option>
            <option value="1.19.4">1.19.4</option>
          </select>
          <label for="instance-loader">Modloader</label>
          <select id="instance-loader" bind:value={newStandaloneLoader}>
            <option value="vanilla">Vanilla</option>
            <option value="fabric">Fabric</option>
            <option value="forge">Forge</option>
            <option value="neoforge">NeoForge</option>
          </select>
          <div class="confirmation-actions">
            <button class="button button-dark" type="button" onclick={() => (instanceCreatorOpen = false)}>Cancelar</button>
            <button class="button button-purple" type="submit">Criar instância</button>
          </div>
        </form>
      </dialog>
    </div>
  {/if}

  {#if groupCreatorOpen}
    <div class="confirm-modal-backdrop" role="presentation" transition:fade={{ duration: 180, easing: cubicOut }} onclick={(event) => {
      if (event.target === event.currentTarget) groupCreatorOpen = false;
    }}>
      <dialog class="confirmation-modal item-editor-modal" open aria-modal="true" aria-labelledby="create-group-title" transition:fly={{ y: 12, duration: 200, easing: cubicOut }}>
        <p class="eyebrow">AGRUPAR INSTÂNCIAS</p>
        <h2 id="create-group-title">Criar grupo</h2>
        <form class="item-editor-form" onsubmit={createInstanceGroup}>
          <label for="group-name">Nome do grupo</label>
          <input id="group-name" type="text" maxlength="40" bind:value={newGroupName} autocomplete="off" />
          <p class="confirmation-copy">{groupSelectedNames.length} instâncias selecionadas serão incluídas.</p>
          <div class="confirmation-actions">
            <button class="button button-dark" type="button" onclick={() => (groupCreatorOpen = false)}>Cancelar</button>
            <button class="button button-purple" type="submit">Criar grupo</button>
          </div>
        </form>
      </dialog>
    </div>
  {/if}

  {#if projectAction && projectActionProject}
    <div
      class="project-action-backdrop"
      role="presentation"
      onclick={(event) => {
        if (event.target === event.currentTarget) closeProjectAction();
      }}
    >
      <dialog open class="project-action-modal" aria-modal="true" aria-labelledby="project-action-title">
        <header class="project-action-heading">
          <div>
            <p class="eyebrow">{projectAction === "create-instance" ? "NOVO PERFIL" : "INSTALAR PROJETO"}</p>
            <h2 id="project-action-title">{projectAction === "create-instance" ? "Criar instância" : "Adicionar à instância"}</h2>
            <p>{projectActionProject.title}</p>
          </div>
          <button class="modal-close" type="button" aria-label="Fechar" disabled={projectActionBusy} onclick={closeProjectAction}><Icon name="close" /></button>
        </header>
        {#if projectActionBusy && exploreProjectVersions.length === 0}
          <div class="explore-message">Carregando versões compatíveis...</div>
        {:else}
          {#if projectActionError}<p class="project-action-error" role="alert">{projectActionError}</p>{/if}
          {#if projectActionNotice}<p class="project-action-success" role="status">{projectActionNotice}</p>{/if}
          {#if projectAction === "create-instance"}
            <label class="project-action-field">
              <span>Nome da instância</span>
              <input type="text" maxlength="40" autocomplete="off" bind:value={newInstanceName} aria-label="Nome da instância" />
            </label>
          {:else}
            <label class="project-action-field">
              <span>Instância de destino</span>
              <select bind:value={selectedInstanceForProject} aria-label="Instância de destino">
                {#each instances as instance (instance.name)}
                  <option value={instance.name}>{instance.name} · {instance.version}</option>
                {/each}
              </select>
            </label>
            {#if exploreCategory === "datapack"}
              <label class="project-action-field">
                <span>Pasta do mundo dentro de saves</span>
                <input type="text" autocomplete="off" bind:value={selectedWorldName} placeholder="Ex.: Survival" aria-label="Pasta do mundo para o data pack" />
              </label>
            {/if}
          {/if}
          <label class="project-action-field">
            <span>Versão do Minecraft</span>
            <select
              bind:value={selectedGameVersion}
              aria-label="Versão do Minecraft para instalação"
              onchange={() => updateProjectVersionSelection()}
            >
              {#each availableGameVersions as gameVersion}
                <option value={gameVersion}>{gameVersion}</option>
              {/each}
            </select>
          </label>
          <label class="project-action-field">
            <span>Modloader</span>
            <select
              bind:value={selectedLoader}
              aria-label="Modloader para instalação"
              onchange={updateProjectVersionSelection}
            >
              {#if exploreCategory !== "mod" && exploreCategory !== "modpack"}
                <option value="">Vanilla / sem modloader</option>
              {/if}
              {#each availableLoaders as loader}
                <option value={loader}>{loader}</option>
              {/each}
            </select>
          </label>
          <label class="project-action-field">
            <span>Versão do projeto</span>
            <select bind:value={selectedProjectVersionId} aria-label="Versão do projeto">
              {#each compatibleProjectVersions as version (version.id)}
                <option value={version.id}>{version.version_number} · {version.name}</option>
              {/each}
            </select>
          </label>
          <p class="project-action-storage">
            {settings.instanceStorageMode === "shared"
              ? "Os arquivos serão colocados na pasta padrão compartilhada do Minecraft."
              : "Os arquivos serão colocados na pasta exclusiva desta instância."}
          </p>
          <footer class="project-action-buttons">
            <button class="button button-dark" type="button" disabled={projectActionBusy} onclick={closeProjectAction}>
              {projectActionCompleted ? "Fechar" : "Cancelar"}
            </button>
            <button
              class="button button-purple"
              type="button"
              disabled={projectActionBusy || !availableGameVersions.length || !compatibleProjectVersions.length || ((exploreCategory === "mod" || exploreCategory === "modpack") && availableLoaders.length > 0 && !selectedLoader)}
              onclick={() => projectActionCompleted ? closeProjectAction() : void confirmProjectAction()}
            >
              {projectActionBusy
                ? "Instalando..."
                : projectActionCompleted
                  ? "Concluir"
                  : projectAction === "create-instance"
                    ? "Criar instância"
                    : "Adicionar à instância"}
            </button>
          </footer>
        {/if}
      </dialog>
    </div>
  {/if}

  {#if settingsModalOpen}
    <div
      class="settings-modal-backdrop"
      role="presentation"
      transition:fade={{ duration: 180, easing: cubicOut }}
      onclick={(event) => {
        if (event.target === event.currentTarget && !pointerDownInsideSettings) closeSettingsModal();
      }}
    >
      <dialog
        open
        class="settings-modal"
        aria-modal="true"
        aria-labelledby="settings-modal-title"
        transition:fly={{ y: 12, duration: 200, easing: cubicOut }}
      >
        <aside class="settings-sidebar">
          <h2>Configurações</h2>
          <nav class="settings-nav" aria-label="Seções de configurações">
            {#each settingsGroups as group}
              <div class="settings-nav-group">
                <span class="settings-nav-label">{group.label}</span>
                {#each group.items as item}
                  <button
                    class:chosen={settingsSection === item.id}
                    class="settings-nav-item"
                    type="button"
                    aria-current={settingsSection === item.id ? "page" : undefined}
                    onclick={() => {
                      settingsSection = item.id;
                      if (item.id !== "appearance") closeColorPicker();
                      if (item.id === "resources") void loadResourceUsage();
                    }}
                  >
                    <Icon name={item.icon} /><strong>{item.label}</strong>
                  </button>
                {/each}
              </div>
            {/each}
          </nav>
          <div class="settings-sidebar-footer"><strong>Starply</strong><small>Launcher · v0.1.0</small></div>
        </aside>
        <section class="settings-main">
          <header class="settings-main-heading">
            <div>
              <p class="eyebrow">{settingsGroups.find((group) => group.items.some((item) => item.id === settingsSection))?.label}</p>
              <h2 id="settings-modal-title">{settingsMetadata[settingsSection].title}</h2>
            </div>
            <button class="modal-close" type="button" aria-label="Fechar configurações" onclick={closeSettingsModal}>
              <Icon name="close" />
            </button>
          </header>
          {#if settingsError}<p class="settings-error" role="alert">{settingsError}</p>{/if}
          <div class="settings-content">
            {#if settingsSection === "game-memory"}
              <section class="settings-section">
                <div class="settings-section-heading"><div><p class="eyebrow">DESEMPENHO</p><h2>Memória do Minecraft</h2></div><span class="memory-value">{settings.memory} GB</span></div>
                <p class="settings-description">Limite de memória RAM reservado para o jogo. Ajuste conforme a memória disponível no seu computador.</p>
                <input class="settings-range" style={`--range-progress:${((settings.memory - 2) / 14) * 100}%`} type="range" min="2" max="16" step="1" value={settings.memory} aria-label="Memória reservada para o Minecraft" oninput={(event) => updateSettings({ memory: Number(event.currentTarget.value) })} />
                <div class="range-labels"><span>2 GB</span><span>16 GB</span></div>
                <div class="settings-hint">A preferência fica salva para você ajustar o uso de memória do jogo.</div>
              </section>
            {:else if settingsSection === "appearance"}
              <section class="settings-section">
                <div class="settings-section-heading"><div><p class="eyebrow">PERSONALIZE A INTERFACE</p><h2>Paleta de cores</h2></div></div>
                <p class="settings-description">Escolha as cores das principais áreas e elementos do launcher.</p>
                <div class="color-settings-grid">
                  {#each appearanceControls as control}
                    <div class="color-setting">
                      <span class="color-setting-label"><strong>{control.label}</strong><small>{control.description}</small></span>
                      <div class="color-setting-controls">
                        <code class="color-hex-value">{getAppearanceHex(settings.appearance[control.key])}</code>
                        <button
                          class="color-picker-trigger"
                          type="button"
                          aria-label={`Selecionar cor de ${control.label}`}
                          aria-expanded={activeColorPicker === control.key}
                          onclick={(event) => toggleColorPicker(control.key, event)}
                          style={`--color-preview: ${settings.appearance[control.key]}`}
                        ></button>
                      </div>
                    </div>
                  {/each}
                </div>
              </section>
              <section class="settings-section">
                <div class="slider-setting">
                  <span><strong>Arredondamento dos cantos</strong><small>Raio das bordas de botões, campos e cartões.</small></span>
                  <span class="slider-value">{settings.radius} px</span>
                </div>
                <input class="settings-range" style={`--range-progress:${(settings.radius / 24) * 100}%`} type="range" min="0" max="24" step="2" value={settings.radius} aria-label="Arredondamento dos cantos" oninput={(event) => updateSettings({ radius: Number(event.currentTarget.value) })} />
                <div class="range-labels"><span>Quadrado · 0 px</span><span>Arredondado · 24 px</span></div>
              </section>
              <section class="settings-section">
                <div class="slider-setting">
                  <span><strong>Zoom do launcher</strong><small>Ajuste a escala de toda a interface.</small></span>
                  <span class="slider-value">{settings.zoom}%</span>
                </div>
                <input class="settings-range" style={`--range-progress:${((settings.zoom - 80) / 45) * 100}%`} type="range" min="80" max="125" step="5" value={settings.zoom} aria-label="Zoom do launcher" oninput={(event) => updateSettings({ zoom: Number(event.currentTarget.value) })} />
                <div class="range-labels"><span>80%</span><span>125%</span></div>
              </section>
            {:else if settingsSection === "launcher"}
              <section class="settings-section">
                <p class="eyebrow">ACESSO E COMPORTAMENTO</p>
                <label class="setting-row">
                  <span><strong>Exigir uma conta para usar o launcher</strong><small>Bloqueia a interface até que uma conta esteja carregada.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.requireAccount} onchange={(event) => updateSettings({ requireAccount: event.currentTarget.checked })} />
                </label>
                <label class="setting-row">
                  <span><strong>Ao fechar, minimizar para a bandeja</strong><small>Mantém o launcher disponível no ícone da bandeja do sistema.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.closeToTray} onchange={(event) => updateCloseToTray(event.currentTarget.checked)} />
                </label>
                <label class="notification-setting-control">
                  <span><strong>Pasta das instâncias</strong><small>Use a pasta padrão do Minecraft ou mantenha os arquivos separados por instância.</small></span>
                  <select value={settings.instanceStorageMode} aria-label="Pasta das instâncias" onchange={(event) => updateSettings({ instanceStorageMode: event.currentTarget.value as InstanceStorageMode })}>
                    <option value="shared">Usar mesma pasta do Minecraft</option>
                    <option value="separate">Separar por instância</option>
                  </select>
                </label>
              </section>
            {:else if settingsSection === "discord"}
              <section class="settings-section">
                <p class="eyebrow">DISCORD RICH PRESENCE</p>
                <label class="setting-row">
                  <span><strong>Mostrar atividade do Starply</strong><small>Exibe no Discord que você está usando o launcher.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.discordEnabled} onchange={(event) => updateDiscordPresence(event.currentTarget.checked)} />
                </label>
                <label class="setting-row">
                  <span><strong>Ocultar mundo e servidor</strong><small>Não exibe o nome do mundo ou servidor na atividade do Discord.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.hideServerDetails} onchange={(event) => updateSettings({ hideServerDetails: event.currentTarget.checked })} />
                </label>
                <p class="settings-hint">O Starply usa automaticamente o aplicativo Discord configurado. O Discord para computador precisa estar aberto.</p>
              </section>
            {:else if settingsSection === "notifications"}
              <section class="settings-section">
                <p class="eyebrow">SONS</p>
                <label class="setting-row">
                  <span><strong>Som para atividades</strong><small>Downloads, atualizações e avisos de tarefas do launcher.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.activitySoundEnabled} onchange={(event) => updateSettings({ activitySoundEnabled: event.currentTarget.checked })} />
                </label>
                <label class="setting-row">
                  <span><strong>Som para mensagens</strong><small>Mensagens diretas, novidades e atualizações da conta.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.messageSoundEnabled} onchange={(event) => updateSettings({ messageSoundEnabled: event.currentTarget.checked })} />
                </label>
                <label class="notification-setting-control">
                  <span><strong>Som da notificação</strong><small>Escolha o toque usado pelas mensagens e atividades.</small></span>
                  <select value={settings.notificationSound} aria-label="Som da notificação" onchange={(event) => updateSettings({ notificationSound: event.currentTarget.value as NotificationSound })}>
                    <option value="soft">Suave</option>
                    <option value="bell">Sino</option>
                    <option value="digital">Digital</option>
                  </select>
                </label>
                <div class="notification-volume-setting">
                  <div class="slider-setting">
                    <span><strong>Volume das notificações</strong><small>Ajuste o volume dos sons do launcher.</small></span>
                    <span class="slider-value">{settings.notificationVolume}%</span>
                  </div>
                  <input class="settings-range" style={`--range-progress:${settings.notificationVolume}%`} type="range" min="0" max="100" step="5" value={settings.notificationVolume} aria-label="Volume das notificações" oninput={(event) => updateSettings({ notificationVolume: Number(event.currentTarget.value) })} />
                  <div class="range-labels"><span>0%</span><span>100%</span></div>
                </div>
                <button class="button button-dark notification-preview-button" type="button" onclick={() => playNotificationSound("message", true)}>Testar som</button>
              </section>
              <section class="settings-section">
                <p class="eyebrow">EXIBIÇÃO</p>
                <label class="notification-setting-control">
                  <span><strong>Contador do botão</strong><small>Mostre a quantidade de avisos ou apenas um indicador.</small></span>
                  <select value={settings.notificationBadgeStyle} aria-label="Contador do botão de notificações" onchange={(event) => updateSettings({ notificationBadgeStyle: event.currentTarget.value as NotificationBadgeStyle })}>
                    <option value="count">Mostrar número</option>
                    <option value="dot">Mostrar apenas um ponto</option>
                  </select>
                </label>
                <label class="notification-setting-control">
                  <span><strong>Localização das notificações</strong><small>Escolha em qual canto os avisos temporários aparecem.</small></span>
                  <select value={settings.notificationPosition} aria-label="Localização das notificações" onchange={(event) => updateSettings({ notificationPosition: event.currentTarget.value as NotificationPosition })}>
                    <option value="top-left">Superior esquerdo</option>
                    <option value="top-center">Superior centralizado</option>
                    <option value="top-right">Superior direito</option>
                    <option value="bottom-left">Inferior esquerdo</option>
                    <option value="bottom-center">Inferior centralizado</option>
                    <option value="bottom-right">Inferior direito</option>
                  </select>
                </label>
              </section>
            {:else if settingsSection === "game-window"}
              <section class="settings-section">
                <p class="eyebrow">INICIALIZAÇÃO</p>
                <label class="setting-row">
                  <span><strong>Iniciar maximizado</strong><small>Abre o Starply maximizado, sem usar o modo de tela cheia.</small></span>
                  <input class="settings-toggle" type="checkbox" checked={settings.startMaximized} onchange={(event) => updateStartMaximized(event.currentTarget.checked)} />
                </label>
              </section>
            {:else if settingsSection === "language"}
              <section class="settings-section">
                <p class="eyebrow">IDIOMA ATUAL</p>
                <h2>Português (Brasil)</h2>
                <p class="settings-description">No momento, esta versão do Starply está disponível em Português (Brasil). Outros idiomas ainda não estão disponíveis.</p>
              </section>
            {:else if settingsSection === "updates"}
              <section class="settings-section">
                <p class="eyebrow">VERSÃO INSTALADA</p>
                <div class="settings-section-heading"><div><h2>Starply 0.1.0</h2><p class="settings-description">Você está usando a versão atual deste pacote.</p></div></div>
                <button class="button button-dark settings-action-button" type="button" onclick={() => showNotice("A verificação de atualizações ainda não está configurada.")}>Verificar atualizações</button>
              </section>
            {:else if settingsSection === "resources"}
              <section class="settings-section">
                <p class="eyebrow">ARQUIVOS LOCAIS</p>
                <div class="settings-section-heading">
                  <div><h2>Armazenamento usado</h2><p class="settings-description">Espaço ocupado pelos arquivos locais do Starply e das instâncias.</p></div>
                  {#if resourceUsage}<span class="memory-value">{formatStorageSize(resourceUsage.totalBytes)}</span>{/if}
                </div>
                <button class="button button-dark settings-action-button" type="button" disabled={resourceUsageLoading} onclick={() => void loadResourceUsage()}>
                  {resourceUsageLoading ? "Calculando..." : "Atualizar"}
                </button>
                {#if resourceUsageError}
                  <p class="settings-error" role="alert">{resourceUsageError}</p>
                {:else if resourceUsageLoading && !resourceUsage}
                  <p class="settings-hint" role="status">Calculando o espaço usado pelos arquivos...</p>
                {:else if resourceUsage?.categories.length}
                  <div class="resource-usage-list">
                    {#each resourceUsage.categories as category (category.name)}
                      <div class="resource-usage-row">
                        <div><strong>{category.name}</strong><span>{formatStorageSize(category.sizeBytes)}</span></div>
                        <div class="resource-usage-track" aria-hidden="true">
                          <span style={`width:${resourceUsage.totalBytes ? (category.sizeBytes / resourceUsage.totalBytes) * 100 : 0}%`}></span>
                        </div>
                      </div>
                    {/each}
                  </div>
                {:else if resourceUsage}
                  <p class="settings-hint">Nenhum arquivo local foi encontrado.</p>
                {/if}
              </section>
            {:else}
              <section class="settings-section">
                <p class="eyebrow">SOBRE O STARPLY</p>
                <h2>Starply Launcher</h2>
                <p class="settings-description">Versão 0.1.0 · Launcher de Minecraft Java Edition.</p>
              </section>
            {/if}
          </div>
        </section>
      </dialog>
      {#each appearanceControls as control}
        {#if activeColorPicker === control.key && colorPickerPosition}
          <div
            class="color-picker-popover"
            role="dialog"
            aria-label={`Cor de ${control.label}`}
            style={`left:${colorPickerPosition.left}px;top:${colorPickerPosition.top}px`}
            transition:fly={{ y: 6, duration: 180, easing: cubicOut }}
          >
            <div class="color-picker-heading">
              <span class="color-picker-preview" style={`--color-preview: ${settings.appearance[control.key]}`}></span>
              <strong>{control.label}</strong>
              <button
                class="color-reset"
                type="button"
                aria-label={`Restaurar cor de ${control.label}`}
                title="Restaurar cor padrão"
                onclick={() => resetAppearanceColor(control.key)}
              ><Icon name="reset" /></button>
            </div>
            <div
              class="color-picker-saturation"
              role="slider"
              aria-label={`Saturação e luminosidade de ${control.label}`}
              aria-valuemin="0"
              aria-valuemax="100"
              aria-valuenow={Math.round(colorValue * 100)}
              aria-valuetext={`Saturação ${Math.round(colorSaturation * 100)}%, luminosidade ${Math.round(colorValue * 100)}%`}
              tabindex="0"
              style={`--picker-hue:${colorHue};--picker-left:${colorSaturation * 100}%;--picker-top:${(1 - colorValue) * 100}%`}
              onpointerdown={(event) => {
                colorPickerDragging = true;
                event.currentTarget.setPointerCapture(event.pointerId);
                updateColorPickerFromPointer(event, control.key);
              }}
              onpointermove={(event) => {
                if (colorPickerDragging) updateColorPickerFromPointer(event, control.key);
              }}
              onpointerup={() => (colorPickerDragging = false)}
              onpointercancel={() => (colorPickerDragging = false)}
              onkeydown={(event) => handleColorPickerKeydown(event, control.key)}
            ><span class="color-picker-handle"></span></div>
            <label class="color-slider-control">
              <span>Matiz</span>
              <input
                class="color-hue-slider"
                type="range"
                min="0"
                max="359"
                value={colorHue}
                aria-label={`Matiz de ${control.label}`}
                oninput={(event) => {
                  colorHue = Number(event.currentTarget.value);
                  updateAppearance(control.key, hsvToHex(colorHue, colorSaturation, colorValue));
                }}
              />
            </label>
            <label class="color-slider-control">
              <span>Transparência <strong>{getAppearanceAlphaPercent(settings.appearance[control.key])}%</strong></span>
              <div class="color-alpha-track" style={`--alpha-color:${getAppearanceHex(settings.appearance[control.key])}`}>
                <input
                  type="range"
                  min="0"
                  max="100"
                  value={getAppearanceAlphaPercent(settings.appearance[control.key])}
                  aria-label={`Transparência de ${control.label}`}
                  oninput={(event) => updateAppearanceAlpha(control.key, Number(event.currentTarget.value))}
                />
              </div>
            </label>
            <label class="color-hex-row">
              <span>HEX</span>
              <input
                class="color-hex-input"
                type="text"
                value={getAppearanceHex(appearanceDrafts[control.key])}
                maxlength="7"
                aria-label={`Código HEX de ${control.label}`}
                spellcheck="false"
                oninput={(event) => updateAppearanceDraft(control.key, event.currentTarget.value)}
              />
            </label>
          </div>
        {/if}
      {/each}
    </div>
  {/if}
  {#if notice}
    <div class="notice-toast" style={notificationToastStyle} role="status" aria-live="polite" transition:fly={{ y: 8, duration: 180, easing: cubicOut }}>
      {notice}
    </div>
  {/if}
</div>
