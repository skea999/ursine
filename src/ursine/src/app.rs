//! Application state, message loop and screen routing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use iced::widget::{button as iced_button, column, container, row, scrollable, svg, text, tooltip};
use iced::{window, Alignment, Color, Element, Fill, Length, Size, Task, Theme};
use iced_gtk_theme as theme;
use iced_headerbar::{read_gtk4_appearance, Gtk4Appearance, HeaderBar, WindowButton};
use ursine_api::{
    validate_installable, Action, ApiError, ApkPackage, ApparmorCheck, ApparmorOutput,
    ApparmorProfileFile, ApparmorView, BoosterConfig, BoosterRegenerateReport, Capability,
    CapabilityReport, CrontabView, ErrorCode, FlatpakInfo, FlatpakPackage, JobFailure, JobOutput,
    JobStatus, LogChunk, LogCursor, LogFile, LogSearchResult, ModuleId, SessionToken,
    ThemeApplyReport, ThemeSnapshot, ThemingStatus, TriState, UpdatesAuto,
};

use crate::aide::{AideOp, AideState};
use crate::apparmor::{ApparmorOp, ApparmorQuery, ApparmorState};
use crate::auditd::AuditdState;
use crate::bluetooth::BluetoothState;
use crate::booster::BoosterState;
use crate::client::{self, AuthSession, ConfigSnapshot, SearchPage};
use crate::crontab::CrontabState;
use crate::disks::DisksState;
use crate::fail2ban::{Fail2banField, Fail2banOp, Fail2banState};
use crate::firewall::FirewallState;
use crate::home::HomeState;
use crate::login::LoginState;
use crate::logs::{LogPhase, LogsState, LOGS_SCROLL_ID};
use crate::lynis::LynisState;
use crate::network::NetworkState;
use crate::niri::NiriState;
use crate::packages::{PackageKind, PackagesState, PatternOp};
use crate::printers::PrintersState;
use crate::scanners::ScannersState;
use crate::services::ServicesState;
use crate::settings::SettingsState;
use crate::snapshots::{SnapAction, SnapSetting, SnapshotsState};
use crate::store::{PendingStoreAction, StoreAction, StoreScope, StoreState};
use crate::theming::ThemingState;
use crate::tracee::TraceeState;
use crate::ui::{self, LayoutMode};
use crate::users::UsersState;
use crate::widgets::button;

const ICON_BRAND: &[u8] = include_bytes!("../assets/icons/nav/brand.svg");
const ICON_OVERVIEW: &[u8] = include_bytes!("../assets/icons/nav/overview.svg");
const ICON_PACKAGES: &[u8] = include_bytes!("../assets/icons/nav/packages.svg");
const ICON_PRINTERS: &[u8] = include_bytes!("../assets/icons/nav/printers.svg");
const ICON_SCANNERS: &[u8] = include_bytes!("../assets/icons/nav/scanners.svg");
const ICON_FIREWALL: &[u8] = include_bytes!("../assets/icons/nav/firewall.svg");
const ICON_SERVICES: &[u8] = include_bytes!("../assets/icons/nav/services.svg");
const ICON_DISKS: &[u8] = include_bytes!("../assets/icons/nav/disks.svg");
const ICON_BLUETOOTH: &[u8] = include_bytes!("../assets/icons/nav/bluetooth.svg");
const ICON_NETWORK: &[u8] = include_bytes!("../assets/icons/nav/network.svg");
const ICON_SNAPSHOTS: &[u8] = include_bytes!("../assets/icons/nav/snapshots.svg");
const ICON_USERS: &[u8] = include_bytes!("../assets/icons/nav/users.svg");
const ICON_NIRI: &[u8] = include_bytes!("../assets/icons/nav/niri.svg");
const ICON_THEMING: &[u8] = include_bytes!("../assets/icons/nav/theming.svg");
const ICON_LOGS: &[u8] = include_bytes!("../assets/icons/nav/logs.svg");
const ICON_CRONTAB: &[u8] = include_bytes!("../assets/icons/nav/crontab.svg");
const ICON_BOOSTER: &[u8] = include_bytes!("../assets/icons/nav/booster.svg");
const ICON_APPARMOR: &[u8] = include_bytes!("../assets/icons/nav/apparmor.svg");
const ICON_TRACEE: &[u8] = include_bytes!("../assets/icons/nav/tracee.svg");
const ICON_AUDITD: &[u8] = include_bytes!("../assets/icons/nav/auditd.svg");
const ICON_FAIL2BAN: &[u8] = include_bytes!("../assets/icons/nav/fail2ban.svg");
const ICON_AIDE: &[u8] = include_bytes!("../assets/icons/nav/aide.svg");
const ICON_LYNIS: &[u8] = include_bytes!("../assets/icons/nav/lynis.svg");
const ICON_SETTINGS: &[u8] = include_bytes!("../assets/icons/nav/settings.svg");
const ICON_SIGNOUT: &[u8] = include_bytes!("../assets/icons/nav/signout.svg");

/// Live session. The token stays in RAM: never written to disk, never logged.
struct Session {
    token: SessionToken,
    expires_in_secs: u64,
}

/// One `job_output` poll page (mirrors the daemon's poll cap).
/// Wayland application id / X11 `WM_CLASS` matching the desktop entry and icon.
const APP_ID: &str = "org.feralos.Ursine";

const JOB_POLL_PAGE_BYTES: u64 = 64 * 1024;
/// Scrollable id for the job output box (snap-to-bottom on new lines).
const JOB_SCROLL_ID: &str = "ursine-job-output";
/// Bytes of terminal text shaped per redraw in the job box (tail only).
const JOB_PANEL_TAIL_BYTES: usize = 16 * 1024;

/// Which panel owns a tracked job (it releases the panel's busy flag when
/// the job completes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOrigin {
    Packages,
    Store,
    Aide,
    Lynis,
}

/// A background package job being polled: exact terminal bytes plus its
/// lifecycle. The output box shows Close only once `status` is `done`.
#[derive(Clone, Debug)]
pub struct JobView {
    pub id: String,
    /// Human label from the action that started the job.
    pub label: String,
    pub origin: JobOrigin,
    /// Reload the owning panel's list when the job completes.
    pub reload: bool,
    /// Next byte offset for the following `job_output` poll.
    pub offset: u64,
    /// Terminal text accumulated so far (append-only).
    pub buffer: String,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    /// Why the job failed, once the daemon has classified it.
    pub failure: Option<JobFailure>,
    pub truncated: bool,
    /// Polling stopped on an error: keep the captured output on screen and
    /// offer Close, but never chain another poll (offset cannot resync).
    pub detached: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PackageTab {
    #[default]
    Nix,
    Apk,
    Flatpak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureEdge {
    ViewScroll,
    WorkspaceSwitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeField {
    TriggerWidth,
    TriggerHeight,
    Delay,
    MaxSpeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrutEdge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    Home,
    Settings,
    Snapshots,
    Users,
    Niri,
    Packages,
    Printers,
    Scanners,
    Firewall,
    Services,
    Disks,
    Bluetooth,
    Network,
    Theming,
    Logs,
    Crontab,
    Booster,
    Apparmor,
    Tracee,
    Auditd,
    Fail2ban,
    Aide,
    Lynis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    Main,
    Confirm,
    Job,
    Browser(BrowserKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind {
    PackageList,
    PackageSearch,
    StoreList,
    StoreSearch,
    Generations,
}

type NavEntry = (&'static str, &'static [u8], Screen, bool, bool, Message);

pub struct App {
    login: LoginState,
    home: HomeState,
    settings: SettingsState,
    store: StoreState,
    snapshots: SnapshotsState,
    users: UsersState,
    niri: NiriState,
    packages: PackagesState,
    package_tab: PackageTab,
    printers: PrintersState,
    scanners: ScannersState,
    firewall: FirewallState,
    services: ServicesState,
    disks: DisksState,
    bluetooth: BluetoothState,
    network: NetworkState,
    theming: ThemingState,
    logs: LogsState,
    crontab: CrontabState,
    booster: BoosterState,
    apparmor: ApparmorState,
    tracee: TraceeState,
    auditd: AuditdState,
    fail2ban: Fail2banState,
    aide: AideState,
    lynis: LynisState,
    screen: Screen,
    /// Live main window.
    main_window: Option<window::Id>,
    windows: BTreeMap<window::Id, WindowKind>,
    window_maximized: BTreeMap<window::Id, bool>,
    main_window_width: f32,
    system_appearance: Gtk4Appearance,
    resolved_theme: Theme,
    appearance_fingerprint: Option<AppearanceFingerprint>,
    appearance_generation: u64,
    opening_modal: Option<WindowKind>,
    /// Password focus still to be confirmed once the widget tree exists.
    login_focus_pending: bool,
    session: Option<Session>,
    /// Bumped on sign-in/sign-out so late async results cannot repopulate a
    /// different session's screens.
    epoch: u64,
    /// Package job currently polled (`job_output`); None when idle.
    job: Option<JobView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AppearanceFingerprint {
    settings: Option<(SystemTime, u64)>,
    css: Option<(SystemTime, u64)>,
}

#[derive(Debug, Clone)]
pub enum Message {
    UserChanged(String),
    PasswordChanged(String),
    SignIn,
    SignInResult(Result<AuthSession, ApiError>),
    WindowOpened(window::Id),
    ChildOpened(window::Id, WindowKind),
    WindowClosed(window::Id),
    WindowCloseRequested(window::Id),
    WindowResized(window::Id, Size),
    WindowFocused(window::Id),
    WindowMaximizedLoaded {
        window: window::Id,
        maximized: bool,
    },
    HeaderDrag(window::Id),
    HeaderMinimize(window::Id),
    HeaderMaximize(window::Id),
    HeaderClose(window::Id),
    RefreshSystemAppearance,
    SystemAppearanceLoaded {
        generation: u64,
        appearance: Box<Gtk4Appearance>,
    },
    CopyText(String),
    CopyJobOutput,
    CapabilitiesLoaded(u64, Result<Vec<CapabilityReport>, ApiError>),
    RefreshCapabilities,
    StatusLoaded(u64, Result<client::SystemStatus, ApiError>),
    OpenSettings,
    ConfigLoaded(u64, Result<ConfigSnapshot, ApiError>),
    InitConfig,
    ConfigInitialized(u64, Result<ConfigSnapshot, ApiError>),
    SetModuleSwitch(ModuleId, TriState),
    ModuleSwitchSaved(u64, Result<ConfigSnapshot, ApiError>),
    /// Persist one manager's "check updates automatically" preference.
    UpdateAutoChanged(String, bool),
    /// `set_update_auto` finished (same snapshot shape as switches).
    UpdateAutoSaved(u64, Result<ConfigSnapshot, ApiError>),
    /// Manual apk/flatpak update check (the on-demand path).
    PackageUpdatesRefreshRequested,
    /// Manual nix update check (`list_nix_updates`, flake metadata compare).
    NixUpdatesRequested,
    /// Pattern-actions input changed (regex over installed names).
    PackagePatternChanged(String),
    /// Client-side filter over the installed/search list.
    PackageFilterChanged(String),
    /// Half-page browser for the installed list.
    PackageListBrowserOpen,
    PackageListBrowserClose,
    /// Installed-list pagination (browser dialog).
    PackageListPagePrevious,
    PackageListPageNext,
    /// Dry-run the pattern against the installed list.
    PackagePatternPreviewRequested,
    /// Pattern preview finished (`would_change` names).
    PackagePatternPreviewFinished(u64, Result<serde_json::Value, ApiError>),
    /// Ask for confirmation before applying the pattern.
    PackagePatternApplyRequested(PatternOp),
    PackagePatternConfirmed,
    PackagePatternCancelled,
    /// `list_nix_updates` finished.
    NixUpdatesLoaded(u64, StoreScope, Result<ursine_api::NixUpdates, ApiError>),
    OpenPackageManager,
    PackageTabChanged(PackageTab),
    OpenSnapshots,
    OpenUsers,
    OpenNiri,
    OpenPrinters,
    OpenScanners,
    OpenFirewall,
    OpenServices,
    OpenDisks,
    OpenBluetooth,
    OpenNetwork,
    RefreshNetwork,
    NetworkLoaded(u64, Result<ursine_api::NetworkView, ApiError>),
    WifiEnabled(bool),
    WifiSsidChanged(String),
    WifiPasswordChanged(String),
    WifiConnect,
    ConnectNetwork(String),
    DisconnectNetwork(String),
    NetworkForgetRequested(String),
    NetworkForgetConfirmed,
    NetworkForgetCancelled,
    NetworkConnectionToggled(String, bool),
    NetworkIpv4Edit(String),
    NetworkIpv4MethodChanged(usize),
    NetworkIpv4Field(u8, String),
    NetworkIpv4Apply,
    NetworkIpv4Cancelled,
    NetworkIpv4Finished(u64, Result<ursine_api::NetworkView, ApiError>),
    NetworkActionFinished(u64, String, Result<ursine_api::NetworkView, ApiError>),
    RefreshBluetooth,
    BluetoothLoaded(u64, Result<ursine_api::BluetoothView, ApiError>),
    BluetoothPower(bool),
    BluetoothScan,
    BluetoothAction(String, ursine_api::BluetoothOp),
    BluetoothActionFinished(u64, String, Result<ursine_api::BluetoothView, ApiError>),
    RefreshDisks,
    DisksLoaded(u64, Result<ursine_api::DiskView, ApiError>),
    DiskFormatRequested(String),
    DiskFormatFstypeChanged(usize),
    DiskConfirmChanged(String),
    DiskFormatConfirmed,
    DiskCreateRequested(String),
    DiskCreateStartChanged(String),
    DiskCreateEndChanged(String),
    DiskCreateConfirmed,
    DiskDeleteRequested(String, u32),
    DiskDeleteConfirmed,
    DiskFlowCancelled,
    DiskFlowFinished(u64, Result<(String, ursine_api::DiskView), ApiError>),
    DiskAction(String, bool),
    DiskActionFinished(u64, String, Result<ursine_api::DiskView, ApiError>),
    RefreshServices,
    ServicesLoaded(u64, Result<Vec<ursine_api::Service>, ApiError>),
    ServiceRequested(String, ursine_api::ServiceOp),
    ServiceConfirmed,
    ServiceCancelled,
    ServiceActionFinished(u64, String, Result<Vec<ursine_api::Service>, ApiError>),
    RefreshFirewall,
    FirewallLoaded(u64, Result<ursine_api::FirewallStatus, ApiError>),
    FirewallZoneChanged(String),
    FirewallDefaultZoneSelected(usize),
    FirewallServiceChanged(String),
    FirewallPortsChanged(String),
    FirewallPortChanged(String),
    FirewallAddService,
    FirewallAddPort,
    FirewallRemoveService(String, String),
    FirewallRemovePort(String, String),
    FirewallReload,
    FirewallEnabledToggled(bool),
    FirewallEnabledConfirmed,
    FirewallEnabledCancelled,
    FirewallCreateService,
    FirewallNewServiceChanged(String),
    FirewallDeleteService(String),
    FirewallDeleteConfirmed,
    FirewallDeleteCancelled,
    FirewallActionFinished(u64, String, Result<ursine_api::FirewallStatus, ApiError>),
    RefreshScanners,
    ScannersLoaded(u64, Result<ursine_api::ScannerConfigView, ApiError>),
    ScannerNameChanged(String),
    ScannerAddressChanged(String),
    ScannerProtocolChanged(usize),
    ScannerSaveRequested,
    ScannerRemoveRequested(String),
    ScannerRemoveConfirmed,
    ScannerRemoveCancelled,
    ScannerDiscoveryToggled(bool),
    ScannerActionFinished(u64, String, Result<ursine_api::ScannerConfigView, ApiError>),
    RefreshPrinters,
    PrintersTick,
    PrintersLoaded(
        u64,
        Result<(Vec<ursine_api::Printer>, Vec<ursine_api::PrintJob>), ApiError>,
    ),
    PrinterNameChanged(String),
    PrinterUriChanged(String),
    PrinterDescriptionChanged(String),
    PrinterLocationChanged(String),
    PrinterAddRequested,
    PrinterAddManualRequested,
    PrinterManualDriverChanged(String),
    PrinterManualPpdChanged(String),
    PrinterManualOptionsChanged(String),
    PrinterSetDefault(String),
    PrinterOptionsNameChanged(String),
    PrinterOptionsChanged(String),
    PrinterOptionsRequested,
    PrinterPause(String, bool),
    PrinterRemoveRequested(String),
    PrinterRemoveConfirmed,
    PrinterRemoveCancelled,
    PrinterCancelAllRequested,
    PrinterCancelConfirmed,
    PrinterCancelCancelled,
    PrinterActionFinished(u64, String, Result<serde_json::Value, ApiError>),
    PackageQueryChanged(String),
    PackageInstallChanged(String),
    PackageInstallRemoteChanged(String),
    PackageScopeChanged(usize),
    PackageSearchRequested,
    PackageSearchClose,
    PackageSearchPagePrevious,
    PackageSearchPageNext,
    PackageInstallRequested,
    PackageInstallDirect(String),
    PackageInstallInfoLoaded(u64, String, Result<FlatpakInfo, ApiError>),
    PackageInstallConfirmed,
    PackageInstallCancelled,
    PackageRefresh,
    PackageUpdateRequested,
    ApkUpgradeRequested(String),
    ApkPreviewRequested,
    FlatpakUpgradeRequested(String),
    PackageUpdateConfirmed,
    PackageUpdateCancelled,
    PackageOrphansRequested,
    PackageOrphansConfirmed,
    PackageOrphansCancelled,
    PackageRemoveRequested(PackageKind, String, String),
    PackageRemoveConfirmed,
    PackageRemoveCancelled,
    PackageApkLoaded(u64, Result<Vec<ApkPackage>, ApiError>),
    PackageApkUpdatesLoaded(u64, u64, Result<client::ApkUpdateCheck, ApiError>),
    PackageApkRepositoriesLoaded(u64, Result<Vec<ursine_api::ApkRepository>, ApiError>),
    PackageApkRepoUrlChanged(String),
    PackageApkRepoTagChanged(String),
    PackageApkRepoAdd,
    PackageApkRepoRemoveRequested(String),
    PackageApkRepoRemoveConfirmed,
    PackageApkRepoRemoveCancelled,
    PackageApkRepoUnmask(String),
    FlatpakRemoteNameChanged(String),
    FlatpakRemoteUrlChanged(String),
    FlatpakRemoteAdd,
    FlatpakRemoteRemoveRequested(String),
    FlatpakRemoteRemoveConfirmed,
    FlatpakRemoteRemoveCancelled,
    FlatpakRemoteFinished(
        u64,
        String,
        Result<Vec<ursine_api::FlatpakRemote>, ApiError>,
    ),
    PackageApkRepoFinished(
        u64,
        String,
        Result<Vec<ursine_api::ApkRepository>, ApiError>,
    ),
    PackagePreviewFinished(u64, Result<String, ApiError>),
    /// Fetch flatpak info and show it as the top message (apk-style
    /// preview, without arming the install confirm).
    FlatpakPreviewRequested,
    FlatpakPreviewFinished(u64, Result<FlatpakInfo, ApiError>),
    PackageFlatpakLoaded(u64, Result<Vec<FlatpakPackage>, ApiError>),
    PackageFlatpakUpdatesLoaded(u64, u64, Result<Vec<FlatpakPackage>, ApiError>),
    PackageFlatpakRemotesLoaded(u64, Result<Vec<ursine_api::FlatpakRemote>, ApiError>),
    PackageApkSearchLoaded(u64, Result<Vec<ApkPackage>, ApiError>),
    PackageFlatpakSearchLoaded(u64, Result<Vec<FlatpakPackage>, ApiError>),
    PackageActionFinished(u64, String, Result<serde_json::Value, ApiError>),
    BackHome,
    SnapshotsLoaded(u64, Result<Box<client::SnapshotPage>, ApiError>),
    RefreshSnapshots,
    SnapshotSectionChanged(String),
    SnapshotRestoreSnapshotChanged(String),
    SnapshotRestoreTargetChanged(String),
    SnapshotCreateRequested,
    SnapshotRestorePreview,
    SnapshotRestorePreviewed(u64, String, String, Result<serde_json::Value, ApiError>),
    SnapshotRestoreConfirmed,
    SnapshotRestoreCancelled,
    SnapshotSettingChanged(SnapSetting, usize),
    SnapshotSettingCustom(SnapSetting, String),
    SaveBtrbkConfig,
    SnapshotSelected(usize),
    SnapshotRemoveSelected,
    SnapshotRemoveAllRequested,
    SnapshotRemoveSourceToggled(String),
    SnapshotDeleteConfirmed,
    SnapshotDeleteCancelled,
    InitBtrbkConfig,
    SnapshotActionFinished(u64, SnapAction, Result<serde_json::Value, ApiError>),
    UsersLoaded(u64, Result<client::UsersPage, ApiError>),
    RefreshUsers,
    NewUserNameChanged(String),
    NewUserFullnameChanged(String),
    NewUserAdminToggled(bool),
    CreateUserRequested,
    UserSelected(u32),
    UserPasswordChanged(String),
    UserPasswordConfirmChanged(String),
    SetPasswordRequested(u32),
    UserGroupsChanged(String),
    SetGroupsRequested(u32),
    DeleteUserRequested(u32),
    DeleteUserConfirmed,
    DeleteUserCancelled,
    UsersActionFinished(u64, String, Result<serde_json::Value, ApiError>),
    NiriLoaded(u64, Result<ursine_api::NiriConfigView, ApiError>),
    RefreshNiri,
    NiriGapsChanged(String),
    NiriGapsPreset(usize),
    NiriCursorSizePreset(usize),
    NiriKeyboardLayoutChanged(String),
    NiriRepeatDelayChanged(String),
    NiriRepeatRateChanged(String),
    NiriTrackLayoutChanged(usize),
    NiriNumlockToggled(bool),
    NiriTouchpadSpeedPreset(usize),
    NiriTouchpadProfileChanged(usize),
    NiriMouseSpeedPreset(usize),
    NiriMouseProfileChanged(usize),
    NiriMouseNaturalScrollToggled(bool),
    NiriBorderWidthChanged(String),
    NiriFocusRingWidthChanged(String),
    NiriStrutChanged(StrutEdge, String),
    NiriScreenshotPathChanged(String),
    NiriHotkeyOverlayToggled(bool),
    NiriOutputModeChanged(usize, String),
    NiriOutputPositionXChanged(usize, String),
    NiriOutputPositionYChanged(usize, String),
    NiriOutputScale(usize, usize),
    NiriOutputTransform(usize, usize),
    NiriOutputVrr(usize, bool),
    NiriOutputNameChanged(String),
    NiriOutputAdd,
    NiriEnvNameChanged(usize, String),
    NiriEnvValueChanged(usize, String),
    NiriEnvAdd,
    NiriEnvRemove(usize),
    NiriEnvNameInputChanged(String),
    NiriEnvValueInputChanged(String),
    NiriSpawnChanged(usize, String),
    NiriSpawnAdd,
    NiriSpawnRemove(usize),
    NiriSpawnInputChanged(String),
    NiriBindKeyChanged(usize, String),
    NiriBindActionChanged(usize, usize),
    NiriBindCustomChanged(usize, String),
    NiriBindArgsChanged(usize, String),
    NiriBindRemove(usize),
    NiriNewBindKeyChanged(String),
    NiriNewBindActionChanged(usize),
    NiriNewBindArgsChanged(String),
    NiriBindAdd,
    NiriStartCapture(usize),
    NiriKeyCaptured(String),
    NiriHotCornerToggled(usize, bool),
    NiriHotCornersOffToggled(bool),
    NiriEdgeChanged(GestureEdge, EdgeField, String),
    NiriAnimationsToggled(bool),
    NiriAnimationsSlowdownChanged(String),
    NiriAnimationsOpenMsChanged(String),
    NiriAnimationsOpenCurveChanged(usize),
    NiriAnimationsCloseMsChanged(String),
    NiriAnimationsCloseCurveChanged(usize),
    NiriTapToggled(bool),
    NiriNaturalScrollToggled(bool),
    NiriDwtToggled(bool),
    NiriCursorSizeChanged(String),
    NiriCursorThemeChanged(String),
    SaveNiriRequested,
    ValidateNiriRequested,
    NiriSaveFinished(u64, Result<ursine_api::NiriConfigView, ApiError>),
    NiriValidateFinished(u64, Result<serde_json::Value, ApiError>),
    StoreLoaded(u64, StoreScope, Result<client::StoreSnapshot, ApiError>),
    RefreshStore,
    StoreAsUserChanged(String),
    StoreSearchChanged(String),
    StoreSearchSubmitted,
    StoreSearchRepoChanged(usize),
    StoreSearchClose,
    StoreSearchPagePrevious,
    StoreSearchPageNext,
    StoreReposLoaded(u64, u64, Result<Vec<ursine_api::NixRepository>, ApiError>),
    StoreRepoNameChanged(String),
    StoreRepoUrlChanged(String),
    StoreScopeChanged(usize),
    StoreUserPicked(usize),
    StoreUsersLoaded(u64, Result<Vec<String>, ApiError>),
    StoreRepoAdd,
    StoreRepoRemoveRequested(String, bool, ursine_api::NixRepoSource),
    StoreRepoRemoveConfirmed,
    StoreRepoRemoveCancelled,
    StoreRepoFinished(
        u64,
        String,
        Result<Vec<ursine_api::NixRepository>, ApiError>,
    ),
    StoreSearchLoaded(u64, u64, StoreScope, Result<SearchPage, ApiError>),
    StoreInstallChanged(String),
    StoreRegexChanged(String),
    /// Client-side filter over the installed/search list.
    StoreFilterChanged(String),
    /// Half-page browsers (installed list, generations).
    StoreListBrowserOpen,
    StoreListBrowserClose,
    StoreGenerationsBrowserOpen,
    StoreGenerationsBrowserClose,
    /// List/generations pagination (browser dialogs).
    StoreListPagePrevious,
    StoreListPageNext,
    StoreGenerationsPagePrevious,
    StoreGenerationsPageNext,
    StoreGenerationChanged(String),
    StoreKeepChanged(String),
    StoreKeepPreset(usize),
    StoreHistoryAgePreset(usize),
    StoreHistoryAgeChanged(String),
    StoreActionRequested(StoreAction),
    StoreActionConfirmed,
    StoreConfirmCancelled,
    StoreActionFinished(
        u64,
        StoreAction,
        StoreScope,
        Result<serde_json::Value, ApiError>,
    ),
    StoreRollbackRequested,
    StoreDiffRequested,
    StorePrunePreview,
    StorePruneApply,
    StoreWipePreview,
    StoreWipeApply,
    /// Redraw tick while a long daemon action is running.
    StoreTick,
    /// One `job_output` poll of the tracked package job (epoch, job id).
    JobPolled(u64, String, Result<JobOutput, ApiError>),
    /// Close a finished job's output box.
    JobClose,
    /// Open the uniform theming section.
    OpenTheming,
    /// `theme_detect` finished.
    ThemingStatusLoaded(u64, Result<ThemingStatus, ApiError>),
    /// `theme_get` finished.
    ThemingSnapshotLoaded(u64, Result<ThemeSnapshot, ApiError>),
    /// Ask for apply confirmation (SPEC: writes happen behind confirm).
    ThemingApply,
    /// Toggle the minimize button of the baseline (GUI checkbox).
    ThemingMinimizeToggled(bool),
    /// User confirmed: propagate the snapshot everywhere.
    ThemingApplyConfirmed,
    /// User cancelled the confirmation.
    ThemingApplyCancelled,
    /// Wallpaper path text changed.
    ThemingWallpaperPathChanged(String),
    /// Set wallpaper pressed: ask for confirmation first.
    ThemingWallpaperRequested,
    /// Confirmation accepted: run `wallpaper_set`.
    ThemingWallpaperConfirmed,
    /// Confirmation dismissed.
    ThemingWallpaperCancelled,
    /// `wallpaper_set` finished (answers whether the palette reads back).
    ThemingWallpaperFinished(u64, Result<bool, ApiError>),
    /// `theme_apply` finished with a per-target report.
    ThemingApplyFinished(u64, Result<ThemeApplyReport, ApiError>),
    /// Open the log viewer (also the Refresh action).
    OpenTracee,
    TraceeLoaded(u64, Result<ursine_api::TraceeStatus, ApiError>),
    TraceeEventsLoaded(u64, Result<ursine_api::TraceeEvents, ApiError>),
    TraceeShowAllToggled(bool),
    TraceeFilterChanged(String),
    TraceeFilterApply,
    OpenLogs,
    /// `log_list` finished.
    LogsListLoaded(u64, Result<Vec<LogFile>, ApiError>),
    /// Dropdown selection: tail this file (index into the list).
    LogsFileSelected(usize),
    /// `log_read` finished for one of the three phases.
    LogsReadLoaded(u64, String, LogPhase, Result<LogChunk, ApiError>),
    /// Line-count input changed (text).
    LogLinesChanged(String),
    /// Re-tail with the typed line count.
    LogLinesApply,
    /// Load the chunk before the current window.
    LogLoadPrevious,
    /// Toggle follow (`tail -f`).
    LogFollowToggled(bool),
    /// Search query changed (text).
    LogSearchQueryChanged(String),
    /// Run the search on the selected file.
    LogSearchRun,
    /// `log_search` finished for `file`.
    LogSearchLoaded(u64, String, Result<LogSearchResult, ApiError>),
    /// Jump to a hit (index into the current hits).
    LogSearchJump(usize),
    /// Open the crontab editor.
    OpenCrontab,
    /// `crontab_get` finished.
    CrontabLoaded(u64, Result<CrontabView, ApiError>),
    /// Editor action: sync the plain-text body from the editor buffer.
    CrontabEdited,
    /// Ask to confirm the save (writes behind confirm).
    CrontabSaveRequested,
    /// User confirmed: replace the crontab.
    CrontabSaveConfirmed,
    /// User cancelled the confirmation.
    CrontabSaveCancelled,
    /// `crontab_set` finished.
    CrontabSaved(u64, Result<CrontabView, ApiError>),
    /// Open the booster config screen.
    OpenBooster,
    /// `booster_config_get` finished.
    BoosterLoaded(u64, Result<BoosterConfig, ApiError>),
    /// One config field edit (wire key, new raw scalar text).
    BoosterField(&'static str, String),
    BoosterSaveRequested,
    /// User confirmed: write `/etc/booster.yaml`.
    BoosterSaveConfirmed,
    BoosterSaveCancelled,
    /// `booster_config_set` finished.
    BoosterSaved(u64, Result<BoosterConfig, ApiError>),
    BoosterRegenRequested,
    /// User confirmed: rebuild the initramfs.
    BoosterRegenConfirmed,
    BoosterRegenCancelled,
    /// `booster_regenerate` finished.
    BoosterRegenFinished(u64, Result<BoosterRegenerateReport, ApiError>),
    /// Open the `AppArmor` screen.
    OpenApparmor,
    /// `apparmor_status` (or a finished mutation) view.
    ApparmorLoaded(u64, Result<ApparmorView, ApiError>),
    /// Select a profile file: loads it into the editor.
    ApparmorFileSelected(String),
    /// `apparmor_profile_get` finished.
    ApparmorProfileLoaded(u64, Result<ApparmorProfileFile, ApiError>),
    /// The editor buffer changed.
    ApparmorEdited,
    /// A mutation was requested (shows its confirmation).
    ApparmorOpRequested(ApparmorOp),
    ApparmorOpConfirmed,
    ApparmorOpCancelled,
    /// A mutation finished with a fresh view.
    ApparmorOpFinished(u64, Result<ApparmorView, ApiError>),
    /// Syntax check of the selected file.
    ApparmorQueryCheck(String),
    ApparmorCheckFinished(u64, Result<ApparmorCheck, ApiError>),
    /// Read-only report (unconfined / features-abi / decode).
    ApparmorQueryRequested(ApparmorQuery),
    ApparmorQueryFinished(u64, Result<ApparmorOutput, ApiError>),
    /// Decode input changed.
    ApparmorDecodeChanged(String),
    /// Open the security report screen.
    OpenLynis,
    /// `lynis_report` finished.
    LynisLoaded(u64, Result<ursine_api::LynisReport, ApiError>),
    /// "Run audit now" pressed.
    LynisAuditRequested,
    /// `lynis_audit` answered its job id (or the refusal).
    LynisAuditStarted(u64, Result<String, ApiError>),
    /// Easyprof input changed (field key, new value).
    ApparmorEasyprofChanged(&'static str, String),

    /// `auditd_status` + `auditd_report` finished.
    AuditdLoaded(
        u64,
        Result<(ursine_api::AuditdStatus, ursine_api::AuditdReport), ApiError>,
    ),
    /// Open the System audit screen.
    OpenAuditd,
    AuditKeyChanged(String),
    AuditTypeChanged(String),
    AuditSinceSelected(usize),
    AuditFailedToggled(bool),
    AuditSearchRun,
    /// `auditd_search` finished.
    AuditSearchLoaded(u64, Result<ursine_api::AuditdSearch, ApiError>),
    /// Open the Login protection screen (fail2ban).
    OpenFail2ban,
    /// Status and saved settings loaded (or the error).
    Fail2banLoaded(
        u64,
        Result<(ursine_api::Fail2banStatus, ursine_api::Fail2banSettings), ApiError>,
    ),
    /// A form input changed.
    Fail2banInput(Fail2banField, String),
    /// A change was requested (shows its confirmation).
    Fail2banRequest(Fail2banOp),
    Fail2banConfirmed,
    Fail2banCancelled,
    /// A confirmed change finished: its success text, or the error.
    Fail2banOpDone(u64, Result<String, ApiError>),
    /// Open the file integrity screen (SPEC-aide).
    OpenAide,
    /// `aide_status` finished.
    AideLoaded(u64, Result<ursine_api::AideStatus, ApiError>),
    /// Check, create or update was pressed (update asks for confirmation first).
    AideOpRequested(AideOp),
    AideOpConfirmed,
    AideOpCancelled,
    /// The job-start call finished; the returned job id is tracked on success.
    AideOpStarted(u64, AideOp, Result<serde_json::Value, ApiError>),
    SignOut,
}

/// Start the iced daemon. One process owns the main window and all child
/// windows; `ursined` still owns every decision.
pub fn run() -> iced::Result {
    iced::daemon(App::new, App::update, App::view)
        .title(App::window_title)
        .theme(App::theme)
        .style(|_, theme| iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        })
        .subscription(App::subscription)
        .run()
}

fn config_home() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    xdg.or_else(|| {
        std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(|home| PathBuf::from(home).join(".config"))
    })
}

fn read_system_appearance() -> Gtk4Appearance {
    config_home()
        .filter(|root| root.is_absolute())
        .map_or_else(Gtk4Appearance::default, |root| read_gtk4_appearance(&root))
}

fn file_fingerprint(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn appearance_fingerprint() -> Option<AppearanceFingerprint> {
    let root = config_home()?;
    let gtk4 = root.join("gtk-4.0");
    Some(AppearanceFingerprint {
        settings: file_fingerprint(&gtk4.join("settings.ini")),
        css: file_fingerprint(&gtk4.join("gtk.css")),
    })
}

fn platform_specific() -> window::settings::PlatformSpecific {
    #[cfg(target_os = "linux")]
    {
        window::settings::PlatformSpecific {
            application_id: APP_ID.to_owned(),
            ..window::settings::PlatformSpecific::default()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        window::settings::PlatformSpecific::default()
    }
}

fn main_window_settings(appearance: &Gtk4Appearance) -> window::Settings {
    window::Settings {
        size: Size::new(ui::MAIN_WINDOW_WIDTH, ui::MAIN_WINDOW_HEIGHT),
        min_size: Some(Size::new(ui::MAIN_MIN_WIDTH, ui::MAIN_MIN_HEIGHT)),
        decorations: false,
        transparent: true,
        exit_on_close_request: false,
        closeable: appearance.buttons.contains(WindowButton::Close),
        minimizable: appearance.buttons.contains(WindowButton::Minimize),
        platform_specific: platform_specific(),
        ..window::Settings::default()
    }
}

fn child_window_settings(appearance: &Gtk4Appearance, size: (f32, f32)) -> window::Settings {
    window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(260.0, 160.0)),
        decorations: false,
        transparent: true,
        exit_on_close_request: false,
        closeable: appearance.buttons.contains(WindowButton::Close),
        minimizable: appearance.buttons.contains(WindowButton::Minimize),
        platform_specific: platform_specific(),
        ..window::Settings::default()
    }
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let system_appearance = read_system_appearance();
        let resolved_theme = theme::theme_for_appearance(&system_appearance);
        let fingerprint = appearance_fingerprint();
        let (main_window, open) = window::open(main_window_settings(&system_appearance));
        ui::set_window_width(ui::MAIN_WINDOW_WIDTH);
        let app = Self {
            login: LoginState::default(),
            home: HomeState::default(),
            settings: SettingsState::default(),
            store: StoreState::default(),
            snapshots: SnapshotsState::default(),
            users: UsersState::default(),
            niri: NiriState::default(),
            packages: PackagesState::default(),
            package_tab: PackageTab::Nix,
            printers: PrintersState::default(),
            scanners: ScannersState::default(),
            firewall: FirewallState::default(),
            services: ServicesState::default(),
            disks: DisksState::default(),
            bluetooth: BluetoothState::default(),
            network: NetworkState::default(),
            theming: ThemingState::default(),
            logs: LogsState::default(),
            crontab: CrontabState::default(),
            booster: BoosterState::default(),
            apparmor: ApparmorState::default(),
            tracee: TraceeState::default(),
            auditd: AuditdState::default(),
            fail2ban: Fail2banState::default(),
            aide: AideState::default(),
            lynis: LynisState::default(),
            screen: Screen::Home,
            main_window: Some(main_window),
            windows: BTreeMap::from([(main_window, WindowKind::Main)]),
            window_maximized: BTreeMap::from([(main_window, false)]),
            main_window_width: ui::MAIN_WINDOW_WIDTH,
            system_appearance,
            resolved_theme,
            appearance_fingerprint: fingerprint,
            appearance_generation: 0,
            opening_modal: None,
            login_focus_pending: true,
            session: None,
            epoch: 0,
            job: None,
        };
        // Focus the password field so the first keystroke lands in it.
        let focus = iced::widget::operation::focus::<Message>(app.login.password_id.clone());
        let open = open.map(Message::WindowOpened);
        (app, Task::batch([open, focus]))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle_message(message);
        let sync = self.sync_windows();
        Task::batch([task, sync])
    }

    fn handle_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::UserChanged(user) => self.login.user = user,
            Message::PasswordChanged(password) => self.login.password = password,
            Message::SignIn => return self.sign_in(),
            Message::SignInResult(result) => return self.finish_sign_in(result),
            Message::CapabilitiesLoaded(epoch, result) => self.finish_capabilities(epoch, result),
            Message::RefreshCapabilities => return self.refresh_capabilities(),
            Message::StatusLoaded(epoch, result) => self.finish_status(epoch, result),
            Message::OpenSettings => return self.open_settings(),
            Message::ConfigLoaded(epoch, result)
            | Message::ConfigInitialized(epoch, result)
            | Message::ModuleSwitchSaved(epoch, result)
            | Message::UpdateAutoSaved(epoch, result) => {
                self.finish_config(epoch, result);
            }
            Message::InitConfig => return self.init_config(),
            Message::SetModuleSwitch(module, value) => {
                return self.set_module_switch(module, value)
            }
            Message::UpdateAutoChanged(manager, enabled) => {
                return self.set_update_auto(manager, enabled)
            }
            Message::PackageUpdatesRefreshRequested => return self.refresh_package_updates(),
            Message::NixUpdatesRequested => return self.request_nix_updates(),
            Message::PackagePatternChanged(value) => {
                self.packages.pattern = value;
                // The preview belonged to the previous pattern.
                self.packages.pattern_result = None;
            }
            Message::PackageFilterChanged(value) => {
                self.packages.installed_filter = value;
                self.packages.installed_page = 0;
            }
            Message::PackageListBrowserOpen => self.packages.list_browser = true,
            Message::PackageListBrowserClose => self.packages.list_browser = false,
            Message::StoreListBrowserOpen => self.store.list_browser = true,
            Message::StoreListBrowserClose => self.store.list_browser = false,
            Message::StoreGenerationsBrowserOpen => self.store.generations_browser = true,
            Message::StoreGenerationsBrowserClose => self.store.generations_browser = false,
            Message::PackageListPagePrevious => {
                self.packages.installed_page = self.packages.installed_page.saturating_sub(1);
            }
            Message::PackageListPageNext => self.packages.installed_page += 1,
            Message::PackageSearchClose => self.packages.search_open = false,
            Message::PackageSearchPagePrevious => {
                self.packages.search_page = self.packages.search_page.saturating_sub(1);
            }
            Message::PackageSearchPageNext => self.packages.search_page += 1,
            Message::StoreListPagePrevious => {
                self.store.installed_page = self.store.installed_page.saturating_sub(1);
            }
            Message::StoreListPageNext => self.store.installed_page += 1,
            Message::StoreSearchClose => self.store.search_open = false,
            Message::StoreSearchPagePrevious => {
                self.store.search_page = self.store.search_page.saturating_sub(1);
            }
            Message::StoreSearchPageNext => self.store.search_page += 1,
            Message::StoreGenerationsPagePrevious => {
                self.store.generations_page = self.store.generations_page.saturating_sub(1);
            }
            Message::StoreGenerationsPageNext => self.store.generations_page += 1,
            Message::PackagePatternPreviewRequested => return self.request_pattern_preview(),
            Message::PackagePatternPreviewFinished(epoch, result) => {
                return self.finish_pattern_preview(epoch, result)
            }
            Message::PackagePatternApplyRequested(op) => {
                let pattern = self.packages.pattern.trim().to_string();
                // Blocked clicks answer with a copyable error instead
                // of doing nothing.
                if pattern.is_empty() {
                    self.packages.error = Some("Enter a pattern.".into());
                } else if self.packages.action_busy || self.packages.busy {
                    self.packages.error = Some("Wait for the current operation to finish.".into());
                } else {
                    self.packages.pending_pattern = Some((op, pattern));
                }
            }
            Message::PackagePatternConfirmed => return self.confirm_pattern(),
            Message::PackagePatternCancelled => self.packages.pending_pattern = None,
            Message::NixUpdatesLoaded(epoch, scope, result) => {
                return self.finish_nix_updates(epoch, scope, result)
            }
            Message::OpenPackageManager => {
                self.screen = Screen::Packages;
                return self.load_package_tab();
            }
            Message::PackageTabChanged(tab) => return self.open_package_tab(tab),
            Message::OpenSnapshots => {
                self.screen = Screen::Snapshots;
                return self.load_snapshots();
            }
            Message::OpenUsers => {
                self.screen = Screen::Users;
                return self.load_users();
            }
            Message::OpenNiri => {
                self.screen = Screen::Niri;
                return self.load_niri();
            }
            Message::OpenPrinters => {
                self.screen = Screen::Printers;
                return self.load_printers();
            }
            Message::OpenScanners => {
                self.screen = Screen::Scanners;
                return self.load_scanners();
            }
            Message::OpenFirewall => {
                self.screen = Screen::Firewall;
                return self.load_firewall();
            }
            Message::OpenServices => {
                self.screen = Screen::Services;
                return self.load_services();
            }
            Message::OpenDisks => {
                self.screen = Screen::Disks;
                return self.load_disks();
            }
            Message::OpenBluetooth => {
                self.screen = Screen::Bluetooth;
                return self.load_bluetooth();
            }
            Message::OpenNetwork => {
                self.screen = Screen::Network;
                return self.load_network();
            }
            Message::OpenTheming => {
                self.screen = Screen::Theming;
                return self.load_theming();
            }
            Message::ThemingStatusLoaded(epoch, result) => {
                return self.finish_theming_status(epoch, result);
            }
            Message::ThemingSnapshotLoaded(epoch, result) => {
                return self.finish_theming_snapshot(epoch, result);
            }
            Message::ThemingMinimizeToggled(show) => self.theming.show_minimize = show,
            Message::ThemingApply => self.theming.confirm_apply = true,
            Message::ThemingApplyConfirmed => return self.apply_theming(),
            Message::ThemingApplyCancelled => self.theming.confirm_apply = false,
            Message::ThemingWallpaperPathChanged(path) => self.theming.wallpaper_path = path,
            Message::ThemingWallpaperRequested => self.theming.confirm_wallpaper = true,
            Message::ThemingWallpaperConfirmed => return self.set_wallpaper(),
            Message::ThemingWallpaperCancelled => self.theming.confirm_wallpaper = false,
            Message::ThemingWallpaperFinished(epoch, result) => {
                return self.finish_wallpaper(epoch, result);
            }
            Message::ThemingApplyFinished(epoch, result) => {
                return self.finish_theming_apply(epoch, result);
            }
            Message::OpenTracee => {
                self.screen = Screen::Tracee;
                return self.load_tracee();
            }
            Message::TraceeLoaded(epoch, result) => {
                return self.finish_tracee_status(epoch, result)
            }
            Message::TraceeEventsLoaded(epoch, result) => {
                return self.finish_tracee_events(epoch, result)
            }
            Message::TraceeShowAllToggled(show) => {
                self.tracee.show_all = show;
                return self.reload_tracee_events();
            }
            Message::TraceeFilterChanged(value) => self.tracee.filter_input = value,
            Message::TraceeFilterApply => {
                self.tracee.filter = self.tracee.filter_input.trim().to_owned();
                return self.reload_tracee_events();
            }
            Message::OpenLogs => {
                self.screen = Screen::Logs;
                return self.load_logs();
            }
            Message::LogsListLoaded(epoch, result) => return self.finish_logs_list(epoch, result),
            Message::LogsFileSelected(index) => return self.select_log_file(index),
            Message::LogsReadLoaded(epoch, file, phase, result) => {
                return self.finish_log_read(epoch, &file, phase, result);
            }
            Message::LogLinesChanged(value) => self.logs.lines_input = value,
            Message::LogLinesApply => return self.apply_log_lines(),
            Message::LogLoadPrevious => return self.load_previous_log(),
            Message::LogFollowToggled(follow) => {
                self.logs.follow = follow;
                if follow {
                    return self.follow_log_poll();
                }
            }
            Message::LogSearchQueryChanged(value) => self.logs.search_input = value,
            Message::LogSearchRun => return self.run_log_search(),
            Message::LogSearchLoaded(epoch, file, result) => {
                return self.finish_log_search(epoch, &file, result);
            }
            Message::LogSearchJump(index) => return self.jump_log_hit(index),
            Message::OpenCrontab => {
                self.screen = Screen::Crontab;
                return self.load_crontab();
            }
            Message::CrontabLoaded(epoch, result) => {
                return self.finish_crontab_loaded(epoch, result)
            }
            Message::CrontabEdited => self.crontab.body = self.crontab.editor.text(),
            Message::CrontabSaveRequested => self.crontab.confirm = true,
            Message::CrontabSaveConfirmed => return self.save_crontab(),
            Message::CrontabSaveCancelled => self.crontab.confirm = false,
            Message::CrontabSaved(epoch, result) => {
                return self.finish_crontab_saved(epoch, result)
            }
            Message::OpenBooster => {
                self.screen = Screen::Booster;
                return self.load_booster();
            }
            Message::BoosterLoaded(epoch, result) => {
                return self.finish_booster_loaded(epoch, result)
            }
            Message::BoosterField(key, value) => self.booster.set_value(key, value),
            Message::BoosterSaveRequested => self.booster.save_confirm = true,
            Message::BoosterSaveConfirmed => return self.save_booster(),
            Message::BoosterSaveCancelled => self.booster.save_confirm = false,
            Message::BoosterSaved(epoch, result) => {
                return self.finish_booster_saved(epoch, result)
            }
            Message::BoosterRegenRequested => self.booster.regen_confirm = true,
            Message::BoosterRegenConfirmed => return self.regenerate_booster(),
            Message::BoosterRegenCancelled => self.booster.regen_confirm = false,
            Message::BoosterRegenFinished(epoch, result) => {
                return self.finish_booster_regen(epoch, result)
            }
            Message::OpenFail2ban => {
                self.screen = Screen::Fail2ban;
                return self.load_fail2ban();
            }
            Message::Fail2banLoaded(epoch, result) => {
                return self.finish_fail2ban_loaded(epoch, result)
            }
            Message::Fail2banInput(field, value) => self.fail2ban.input(field, value),
            Message::Fail2banRequest(op) => self.fail2ban.pending = Some(op),
            Message::Fail2banConfirmed => return self.run_fail2ban_op(),
            Message::Fail2banCancelled => self.fail2ban.pending = None,
            Message::Fail2banOpDone(epoch, result) => {
                return self.finish_fail2ban_op(epoch, result)
            }
            Message::OpenAide => {
                self.screen = Screen::Aide;
                return self.load_aide();
            }
            Message::AideLoaded(epoch, result) => return self.finish_aide_loaded(epoch, result),
            Message::AideOpRequested(op) => {
                if op == AideOp::Update {
                    self.aide.pending_update = true;
                } else {
                    return self.run_aide_op(op);
                }
            }
            Message::AideOpConfirmed => return self.run_aide_op(AideOp::Update),
            Message::AideOpCancelled => self.aide.pending_update = false,
            Message::AideOpStarted(epoch, op, result) => {
                return self.finish_aide_started(epoch, op, result);
            }
            Message::OpenApparmor => {
                self.screen = Screen::Apparmor;
                return self.load_apparmor();
            }
            Message::ApparmorLoaded(epoch, result) => {
                return self.finish_apparmor_loaded(epoch, result)
            }
            Message::ApparmorFileSelected(path) => return self.select_apparmor_file(path),
            Message::ApparmorProfileLoaded(epoch, result) => {
                return self.finish_apparmor_profile(epoch, result)
            }
            Message::ApparmorEdited => self.apparmor.editor_body = self.apparmor.editor.text(),
            Message::ApparmorOpRequested(op) => {
                self.apparmor.pending = Some(op);
            }
            Message::ApparmorOpConfirmed => return self.run_apparmor_op(),
            Message::ApparmorOpCancelled => self.apparmor.pending = None,
            Message::ApparmorOpFinished(epoch, result) => {
                return self.finish_apparmor_op(epoch, result)
            }
            Message::ApparmorQueryCheck(path) => return self.run_apparmor_check(path),
            Message::ApparmorCheckFinished(epoch, result) => {
                return self.finish_apparmor_check(epoch, result)
            }
            Message::ApparmorQueryRequested(query) => return self.run_apparmor_query(query),
            Message::ApparmorQueryFinished(epoch, result) => {
                return self.finish_apparmor_query(epoch, result)
            }
            Message::ApparmorDecodeChanged(value) => self.apparmor.decode_input = value,
            Message::OpenLynis => {
                self.screen = Screen::Lynis;
                return self.load_lynis();
            }
            Message::LynisLoaded(epoch, result) => return self.finish_lynis_loaded(epoch, result),
            Message::LynisAuditRequested => return self.start_lynis_audit(),
            Message::LynisAuditStarted(epoch, result) => {
                return self.finish_lynis_audit_started(epoch, result)
            }
            Message::ApparmorEasyprofChanged(field, value) => match field {
                "binary" => self.apparmor.easyprof_binary = value,
                "template" => self.apparmor.easyprof_template = value,
                "groups" => self.apparmor.easyprof_groups = value,
                "vars" => self.apparmor.easyprof_vars = value,
                other => debug_assert!(false, "unknown easyprof field {other}"),
            },
            Message::OpenAuditd => {
                self.screen = Screen::Auditd;
                return self.load_auditd();
            }
            Message::AuditdLoaded(epoch, result) => {
                return self.finish_auditd_loaded(epoch, result)
            }
            Message::AuditKeyChanged(value) => self.auditd.key_input = value,
            Message::AuditTypeChanged(value) => self.auditd.type_input = value,
            Message::AuditSinceSelected(index) => self.auditd.since_index = index,
            Message::AuditFailedToggled(value) => self.auditd.failed_only = value,
            Message::AuditSearchRun => return self.run_auditd_search(),
            Message::AuditSearchLoaded(epoch, result) => {
                return self.finish_auditd_search(epoch, result)
            }
            Message::RefreshNetwork => return self.load_network(),
            Message::NetworkLoaded(epoch, result) => return self.finish_network(epoch, result),
            Message::WifiEnabled(enabled) => {
                return self.network_action("wifi", client::wifi_enabled(self.token(), enabled))
            }
            Message::WifiSsidChanged(value) => self.network.ssid = value,
            Message::WifiPasswordChanged(value) => self.network.password = value,
            Message::WifiConnect => {
                return self.network_action(
                    "connect",
                    client::connect_wifi(
                        self.token(),
                        self.network.ssid.trim().to_string(),
                        self.network.password.clone(),
                    ),
                )
            }
            Message::ConnectNetwork(device) => {
                return self
                    .network_action("connect", client::connect_network(self.token(), device))
            }
            Message::DisconnectNetwork(device) => {
                return self.network_action(
                    "disconnect",
                    client::disconnect_network(self.token(), device),
                )
            }
            Message::NetworkForgetRequested(connection) => {
                self.network.pending_forget = Some(connection);
            }
            Message::NetworkForgetConfirmed => {
                if let Some(connection) = self.network.pending_forget.take() {
                    return self.network_action(
                        "Connection forgotten.",
                        client::forget_network(self.token(), connection),
                    );
                }
            }
            Message::NetworkForgetCancelled => self.network.pending_forget = None,
            Message::NetworkConnectionToggled(connection, up) => {
                let label = if up {
                    "Connection activated."
                } else {
                    "Connection deactivated."
                };
                return self.network_action(
                    label,
                    client::set_network_connection(self.token(), connection, up),
                );
            }
            Message::NetworkIpv4Edit(connection) => {
                self.network.open_ipv4(connection);
            }
            Message::NetworkIpv4MethodChanged(index) => {
                if let Some(form) = self.network.ipv4.as_mut() {
                    form.static_ip = index == 1;
                }
            }
            Message::NetworkIpv4Field(field, value) => {
                if let Some(form) = self.network.ipv4.as_mut() {
                    match field {
                        0 => form.addresses = value,
                        1 => form.gateway = value,
                        _ => form.dns = value,
                    }
                }
            }
            Message::NetworkIpv4Cancelled => {
                if let Some(form) = self.network.ipv4.as_mut() {
                    if form.confirm {
                        form.confirm = false;
                    } else {
                        self.network.ipv4 = None;
                    }
                }
            }
            Message::NetworkIpv4Finished(epoch, result) => {
                return self.finish_network_ipv4(epoch, result);
            }
            Message::NetworkIpv4Apply => {
                let armed = self.network.ipv4.as_ref().is_some_and(|form| form.confirm);
                if armed {
                    let Some(_session) = &self.session else {
                        return Task::none();
                    };
                    if self.network.action_busy || self.job.is_some() {
                        return Task::none();
                    }
                    let Some(form) = self.network.ipv4.as_mut() else {
                        return Task::none();
                    };
                    // Stay open until the reply: an error keeps the typed
                    // input (confirm re-arms), success closes the form.
                    form.confirm = false;
                    let connection = form.connection.clone();
                    let method = if form.static_ip { "static" } else { "dhcp" };
                    let addresses: Vec<String> = if form.static_ip {
                        form.addresses
                            .split(',')
                            .map(str::trim)
                            .filter(|value| !value.is_empty())
                            .map(str::to_string)
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let gateway = if form.static_ip && !form.gateway.trim().is_empty() {
                        Some(form.gateway.trim().to_string())
                    } else {
                        None
                    };
                    let dns: Vec<String> = if form.static_ip {
                        form.dns.split_whitespace().map(str::to_string).collect()
                    } else {
                        Vec::new()
                    };
                    let token = self.token();
                    let epoch = self.epoch;
                    self.network.action_busy = true;
                    self.network.error = None;
                    self.network.message = None;
                    return Task::future(async move {
                        let result = client::set_network_ipv4(
                            token,
                            connection,
                            method.to_string(),
                            addresses,
                            gateway,
                            dns,
                        )
                        .await;
                        Message::NetworkIpv4Finished(epoch, result)
                    });
                } else if let Some(form) = self.network.ipv4.as_mut() {
                    form.confirm = true;
                }
            }
            Message::NetworkActionFinished(epoch, label, result) => {
                return self.finish_network_action(epoch, &label, result)
            }
            Message::RefreshBluetooth => return self.load_bluetooth(),
            Message::BluetoothLoaded(epoch, result) => return self.finish_bluetooth(epoch, result),
            Message::BluetoothPower(on) => {
                return self.bluetooth_action("power", client::bluetooth_power(self.token(), on))
            }
            Message::BluetoothScan => {
                return self.bluetooth_action("scan", client::bluetooth_scan(self.token()))
            }
            Message::BluetoothAction(address, op) => {
                return self.bluetooth_action(
                    "device",
                    client::bluetooth_action(self.token(), address, op),
                )
            }
            Message::BluetoothActionFinished(epoch, label, result) => {
                return self.finish_bluetooth_action(epoch, &label, result)
            }
            Message::RefreshDisks => return self.load_disks(),
            Message::DisksLoaded(epoch, result) => return self.finish_disks(epoch, result),
            Message::DiskFormatRequested(path) => {
                self.disks.cancel_flow();
                self.disks.format_target = Some(path);
            }
            Message::DiskFormatFstypeChanged(index) => {
                self.disks.fstype_index = index;
            }
            Message::DiskConfirmChanged(value) => self.disks.confirm_device = value,
            Message::DiskFormatConfirmed => {
                let Some(target) = self.disks.format_target.clone() else {
                    return Task::none();
                };
                let fstype = ursine_api::DISK_FSTYPES
                    .get(self.disks.fstype_index)
                    .copied()
                    .unwrap_or("ext4")
                    .to_string();
                let confirm = self.disks.confirm_device.clone();
                return self.disk_flow(
                    "Partition formatted.",
                    client::disk_format(self.token(), target, fstype, confirm),
                );
            }
            Message::DiskCreateRequested(path) => {
                self.disks.cancel_flow();
                self.disks.create_target = Some(path);
            }
            Message::DiskCreateStartChanged(value) => self.disks.create_start = value,
            Message::DiskCreateEndChanged(value) => self.disks.create_end = value,
            Message::DiskCreateConfirmed => {
                let Some(target) = self.disks.create_target.clone() else {
                    return Task::none();
                };
                let (Ok(start), Ok(end)) = (
                    self.disks.create_start.trim().parse::<u64>(),
                    self.disks.create_end.trim().parse::<u64>(),
                ) else {
                    self.disks.error = Some("Start and end must be MiB numbers.".into());
                    return Task::none();
                };
                let confirm = self.disks.confirm_device.clone();
                return self.disk_flow(
                    "Partition created.",
                    client::disk_partition_create(self.token(), target, start, end, confirm),
                );
            }
            Message::DiskDeleteRequested(path, number) => {
                self.disks.cancel_flow();
                self.disks.delete_target = Some((path, number));
            }
            Message::DiskDeleteConfirmed => {
                let Some((target, number)) = self.disks.delete_target.clone() else {
                    return Task::none();
                };
                let confirm = self.disks.confirm_device.clone();
                return self.disk_flow(
                    "Partition deleted.",
                    client::disk_partition_delete(self.token(), target, number, confirm),
                );
            }
            Message::DiskFlowCancelled => self.disks.cancel_flow(),
            Message::DiskFlowFinished(epoch, result) => {
                return self.finish_disk_flow(epoch, result);
            }
            Message::DiskAction(device, mount) => return self.disk_action(device, mount),
            Message::DiskActionFinished(epoch, label, result) => {
                return self.finish_disk_action(epoch, &label, result)
            }
            Message::RefreshServices => return self.load_services(),
            Message::ServicesLoaded(epoch, result) => return self.finish_services(epoch, result),
            Message::ServiceRequested(name, op) => self.services.pending = Some((name, op)),
            Message::ServiceConfirmed => return self.confirm_service(),
            Message::ServiceCancelled => self.services.pending = None,
            Message::ServiceActionFinished(epoch, name, result) => {
                return self.finish_service_action(epoch, &name, result)
            }
            Message::RefreshFirewall => return self.load_firewall(),
            Message::FirewallLoaded(epoch, result) => return self.finish_firewall(epoch, result),
            Message::FirewallZoneChanged(value) => self.firewall.zone = value,
            Message::FirewallDefaultZoneSelected(index) => {
                if let Some(status) = &self.firewall.status {
                    if let Some(zone) = status.zones.get(index) {
                        return self.firewall_action(
                            "default",
                            client::firewall_set_default(self.token(), zone.name.clone()),
                        );
                    }
                }
            }
            Message::FirewallServiceChanged(value) => self.firewall.service = value,
            Message::FirewallPortsChanged(value) => self.firewall.new_service_ports = value,
            Message::FirewallPortChanged(value) => self.firewall.port = value,
            Message::FirewallAddService => {
                return self.firewall_action(
                    "add service",
                    client::firewall_add_service(
                        self.token(),
                        self.firewall.zone.clone(),
                        self.firewall.service.trim().to_string(),
                    ),
                )
            }
            Message::FirewallAddPort => {
                return self.firewall_action(
                    "add port",
                    client::firewall_add_port(
                        self.token(),
                        self.firewall.zone.clone(),
                        self.firewall.port.trim().to_string(),
                    ),
                )
            }
            Message::FirewallRemoveService(zone, service) => {
                return self.firewall_action(
                    "remove service",
                    client::firewall_remove_service(self.token(), zone, service),
                )
            }
            Message::FirewallRemovePort(zone, port) => {
                return self.firewall_action(
                    "remove port",
                    client::firewall_remove_port(self.token(), zone, port),
                )
            }
            Message::FirewallEnabledToggled(enabled) => {
                // Turning filtering off is security-sensitive: confirm
                // first (mirrors the CLI --yes rule for enabled=false).
                if enabled {
                    return self.firewall_action(
                        "Firewall filtering enabled.",
                        client::firewall_set_enabled(self.token(), true),
                    );
                }
                self.firewall.pending_disable = true;
            }
            Message::FirewallEnabledConfirmed => {
                self.firewall.pending_disable = false;
                return self.firewall_action(
                    "Firewall filtering disabled (default zone target ACCEPT).",
                    client::firewall_set_enabled(self.token(), false),
                );
            }
            Message::FirewallEnabledCancelled => self.firewall.pending_disable = false,
            Message::FirewallCreateService => {
                let service = self.firewall.new_service.trim().to_string();
                if service.is_empty() {
                    self.firewall.error = Some("Enter a service name.".into());
                } else {
                    let ports: Vec<String> = self
                        .firewall
                        .new_service_ports
                        .split_whitespace()
                        .map(str::to_string)
                        .collect();
                    self.firewall.new_service.clear();
                    self.firewall.new_service_ports.clear();
                    return self.firewall_action(
                        "Custom service created.",
                        client::firewall_create_service(self.token(), service, ports),
                    );
                }
            }
            Message::FirewallNewServiceChanged(value) => self.firewall.new_service = value,
            Message::FirewallDeleteService(service) => {
                // Confirmation first (SPEC + Cockpit destructive rule).
                self.firewall.pending_delete = Some(service);
            }
            Message::FirewallDeleteConfirmed => {
                if let Some(service) = self.firewall.pending_delete.take() {
                    return self.firewall_action(
                        "Custom service deleted.",
                        client::firewall_delete_service(self.token(), service),
                    );
                }
            }
            Message::FirewallDeleteCancelled => self.firewall.pending_delete = None,
            Message::FirewallReload => {
                return self.firewall_action("reload", client::firewall_reload(self.token()))
            }
            Message::FirewallActionFinished(epoch, label, result) => {
                return self.finish_firewall_action(epoch, &label, result)
            }
            Message::RefreshScanners => return self.load_scanners(),
            Message::ScannersLoaded(epoch, result) => return self.finish_scanners(epoch, result),
            Message::ScannerNameChanged(value) => self.scanners.name = value,
            Message::ScannerAddressChanged(value) => self.scanners.address = value,
            Message::ScannerProtocolChanged(index) => self.scanners.protocol = index,
            Message::ScannerSaveRequested => return self.save_scanner(),
            Message::ScannerRemoveRequested(name) => {
                self.scanners.pending_remove = Some(name);
            }
            Message::ScannerRemoveConfirmed => return self.remove_scanner(),
            Message::ScannerRemoveCancelled => self.scanners.pending_remove = None,
            Message::ScannerDiscoveryToggled(enabled) => {
                return self.set_scanner_discovery(enabled)
            }
            Message::ScannerActionFinished(epoch, label, result) => {
                return self.finish_scanner_action(epoch, &label, result)
            }
            Message::RefreshPrinters => return self.load_printers(),
            Message::PrintersTick => return self.load_printers_silent(),
            Message::PrintersLoaded(epoch, result) => return self.finish_printers(epoch, result),
            Message::PrinterNameChanged(value) => self.printers.name = value,
            Message::PrinterUriChanged(value) => self.printers.uri = value,
            Message::PrinterDescriptionChanged(value) => self.printers.description = value,
            Message::PrinterLocationChanged(value) => self.printers.location = value,
            Message::PrinterAddRequested => return self.add_printer(),
            Message::PrinterAddManualRequested => return self.add_printer_manual(),
            Message::PrinterManualDriverChanged(value) => self.printers.manual_driver = value,
            Message::PrinterManualPpdChanged(value) => self.printers.manual_ppd = value,
            Message::PrinterManualOptionsChanged(value) => self.printers.manual_options = value,
            Message::PrinterOptionsNameChanged(value) => self.printers.options_name = value,
            Message::PrinterOptionsChanged(value) => self.printers.options_text = value,
            Message::PrinterOptionsRequested => return self.set_printer_options(),
            Message::PrinterSetDefault(name) => {
                return self
                    .printer_action("default", client::set_default_printer(self.token(), name))
            }
            Message::PrinterPause(name, pause) => {
                return self
                    .printer_action("pause", client::pause_printer(self.token(), name, pause))
            }
            Message::PrinterRemoveRequested(name) => self.printers.pending_remove = Some(name),
            Message::PrinterRemoveConfirmed => {
                if let Some(name) = self.printers.pending_remove.take() {
                    return self
                        .printer_action("remove", client::remove_printer(self.token(), name));
                }
            }
            Message::PrinterRemoveCancelled => self.printers.pending_remove = None,
            Message::PrinterCancelAllRequested => self.printers.pending_cancel = true,
            Message::PrinterCancelConfirmed => {
                self.printers.pending_cancel = false;
                return self
                    .printer_action("cancel", client::cancel_printer_jobs(self.token(), None));
            }
            Message::PrinterCancelCancelled => self.printers.pending_cancel = false,
            Message::PrinterActionFinished(epoch, label, result) => {
                return self.finish_printer_action(epoch, &label, result)
            }
            Message::PackageQueryChanged(value) => self.packages.query = value,
            Message::PackageInstallChanged(value) => self.packages.install = value,
            Message::PackageScopeChanged(index) => {
                // An in-flight size lookup would repopulate the confirm with
                // the previous installation's numbers: ignore while busy.
                if !self.packages.action_busy {
                    self.packages.system = index == 0;
                    // Results belong to the previous installation.
                    self.packages.search_open = false;
                    // Sizes fetched for the previous installation are stale.
                    self.packages.pending_install = None;
                    return self.load_packages(self.packages.kind.unwrap_or(PackageKind::Apk));
                }
            }
            Message::PackageSearchRequested => return self.search_packages(),
            Message::PackageInstallRequested => return self.install_package_input(),
            Message::PackageInstallDirect(id) => {
                // Acting from the browser closes it: the confirmation
                // (or the job panel) lives on the page underneath.
                self.packages.list_browser = false;
                return self.install_package(id);
            }
            Message::PackageInstallRemoteChanged(name) => {
                // Sizes already fetched for another remote would mislabel
                // the confirm: drop it and make the user ask again.
                if !self.packages.action_busy {
                    self.packages.install_remote = name;
                    self.packages.pending_install = None;
                }
            }
            Message::PackageInstallInfoLoaded(epoch, app_id, result) => {
                return self.finish_flatpak_install_info(epoch, app_id, result);
            }
            Message::PackageInstallConfirmed => return self.confirm_flatpak_install(),
            Message::PackageInstallCancelled => self.packages.pending_install = None,
            Message::PackageRefresh => {
                return self.load_packages(self.packages.kind.unwrap_or(PackageKind::Apk))
            }
            Message::PackageUpdateRequested => {
                self.packages.pending_update = self.packages.kind;
            }
            Message::PackageUpdateConfirmed => return self.confirm_package_update(),
            Message::PackageUpdateCancelled => self.packages.pending_update = None,
            Message::PackageOrphansRequested => self.packages.pending_orphans = true,
            Message::PackageOrphansCancelled => self.packages.pending_orphans = false,
            Message::PackageOrphansConfirmed => {
                self.packages.pending_orphans = false;
                return self.confirm_flatpak_orphans();
            }
            Message::PackageRemoveRequested(kind, name, id) => {
                self.packages.list_browser = false;
                self.packages.pending_remove = Some((kind, name, id));
            }
            Message::PackageRemoveConfirmed => return self.confirm_package_remove(),
            Message::PackageRemoveCancelled => self.packages.pending_remove = None,
            Message::ApkUpgradeRequested(package) => {
                self.packages.list_browser = false;
                return self.upgrade_apk_package(package);
            }
            Message::ApkPreviewRequested => return self.preview_apk_package(),
            Message::FlatpakPreviewRequested => return self.preview_flatpak_package(),
            Message::FlatpakPreviewFinished(epoch, result) => {
                if epoch != self.epoch {
                    return Task::none();
                }
                self.packages.action_busy = false;
                match result {
                    Ok(info) => {
                        let mut lines = vec![format!("{} — {}", info.name, info.app_id)];
                        if !info.version.is_empty() {
                            lines.push(format!("Version: {}", info.version));
                        }
                        if !info.download_size.is_empty() {
                            lines.push(format!("Download size: {}", info.download_size));
                        }
                        if !info.installed_size.is_empty() {
                            lines.push(format!("Installed size: {}", info.installed_size));
                        }
                        if !info.runtime.is_empty() {
                            lines.push(format!("Runtime: {}", info.runtime));
                        }
                        if !info.remote.is_empty() {
                            lines.push(format!("Remote: {}", info.remote));
                        }
                        self.packages.message = Some(lines.join("\n"));
                        self.packages.error = None;
                    }
                    Err(error) => {
                        if self.handle_session_error(&error) {
                            return Task::none();
                        }
                        self.packages.error = Some(friendly(&error));
                    }
                }
            }
            Message::FlatpakUpgradeRequested(app_id) => {
                self.packages.list_browser = false;
                return self.upgrade_flatpak_package(app_id);
            }
            Message::PackageApkLoaded(epoch, result) => return self.finish_apk(epoch, result),
            Message::PackageApkUpdatesLoaded(epoch, seq, result) => {
                return self.finish_apk_updates(epoch, seq, result)
            }
            Message::PackageApkRepositoriesLoaded(epoch, result) => {
                return self.finish_apk_repositories(epoch, result)
            }
            Message::PackageApkRepoUrlChanged(value) => self.packages.apk_repo_url = value,
            Message::PackageApkRepoTagChanged(value) => self.packages.apk_repo_tag = value,
            Message::PackageApkRepoAdd => {
                let url = self.packages.apk_repo_url.trim().to_string();
                if url.is_empty() {
                    self.packages.error = Some("Enter a repository URL.".into());
                } else {
                    let tag = self.packages.apk_repo_tag.trim().to_string();
                    let tag = if tag.is_empty() { None } else { Some(tag) };
                    // Inputs clear only on success (finish_apk_repo).
                    return self.apk_repo_action(
                        "Repository saved.",
                        client::apk_add_repository(self.token(), url, tag),
                    );
                }
            }
            Message::PackageApkRepoRemoveRequested(url) => {
                self.packages.pending_apk_repo_remove = Some(url);
            }
            Message::PackageApkRepoRemoveConfirmed => {
                if let Some(url) = self.packages.pending_apk_repo_remove.take() {
                    return self.apk_repo_action(
                        "Repository removed.",
                        client::apk_remove_repository(self.token(), url),
                    );
                }
            }
            Message::PackageApkRepoRemoveCancelled => {
                self.packages.pending_apk_repo_remove = None;
            }
            Message::PackageApkRepoFinished(epoch, label, result) => {
                return self.finish_apk_repo(epoch, &label, result);
            }
            Message::PackageApkRepoUnmask(url) => {
                return self.apk_repo_action(
                    "Repository unmasked.",
                    client::apk_add_repository(self.token(), url, None),
                )
            }
            Message::PackagePreviewFinished(epoch, result) => {
                if epoch != self.epoch {
                    return Task::none();
                }
                self.packages.action_busy = false;
                match result {
                    Ok(output) => {
                        self.packages.message =
                            Some(output.lines().take(8).collect::<Vec<_>>().join("\n"));
                    }
                    Err(error) => {
                        if self.handle_session_error(&error) {
                            return Task::none();
                        }
                        self.packages.error = Some(friendly(&error));
                    }
                }
                return Task::none();
            }
            Message::PackageFlatpakLoaded(epoch, result) => {
                return self.finish_flatpak(epoch, result)
            }
            Message::PackageFlatpakUpdatesLoaded(epoch, seq, result) => {
                return self.finish_flatpak_updates(epoch, seq, result)
            }
            Message::PackageFlatpakRemotesLoaded(epoch, result) => {
                return self.finish_flatpak_remotes(epoch, result)
            }
            Message::FlatpakRemoteNameChanged(value) => self.packages.flatpak_remote_name = value,
            Message::FlatpakRemoteUrlChanged(value) => self.packages.flatpak_remote_url = value,
            Message::FlatpakRemoteAdd => {
                let name = self.packages.flatpak_remote_name.trim().to_string();
                let url = self.packages.flatpak_remote_url.trim().to_string();
                if name.is_empty() || url.is_empty() {
                    self.packages.error = Some("Enter a remote name and a location URL.".into());
                } else {
                    let system = self.packages.system;
                    return self.flatpak_remote_action(
                        "Remote added.",
                        client::flatpak_add_remote(self.token(), name, url, system),
                    );
                }
            }
            Message::FlatpakRemoteRemoveRequested(name) => {
                let system = self.packages.system;
                self.packages.pending_flatpak_remote_remove = Some((name, system));
            }
            Message::FlatpakRemoteRemoveConfirmed => {
                if self.packages.action_busy || self.job.is_some() {
                    return Task::none();
                }
                if let Some((name, system)) = self.packages.pending_flatpak_remote_remove.take() {
                    return self.flatpak_remote_action(
                        "Remote removed.",
                        client::flatpak_remove_remote(self.token(), name, system),
                    );
                }
            }
            Message::FlatpakRemoteRemoveCancelled => {
                self.packages.pending_flatpak_remote_remove = None;
            }
            Message::FlatpakRemoteFinished(epoch, label, result) => {
                return self.finish_flatpak_remote(epoch, &label, result);
            }
            Message::PackageApkSearchLoaded(epoch, result) => {
                return self.finish_apk_search(epoch, result)
            }
            Message::PackageFlatpakSearchLoaded(epoch, result) => {
                return self.finish_flatpak_search(epoch, result)
            }
            Message::PackageActionFinished(epoch, label, result) => {
                return self.finish_package_action(epoch, &label, result)
            }
            Message::SnapshotsLoaded(epoch, result) => return self.finish_snapshots(epoch, result),
            Message::RefreshSnapshots => return self.load_snapshots(),
            Message::SnapshotSectionChanged(value) => self.snapshots.section = value,
            Message::SnapshotRestoreSnapshotChanged(value) => {
                self.snapshots.restore_snapshot = value;
            }
            Message::SnapshotRestoreTargetChanged(value) => self.snapshots.restore_target = value,
            Message::SnapshotCreateRequested => return self.create_snapshot(),
            Message::SnapshotRestorePreview => return self.preview_restore(),
            Message::SnapshotRestorePreviewed(epoch, snapshot, target, result) => {
                return self.finish_restore_preview(epoch, snapshot, target, result)
            }
            Message::SnapshotRestoreConfirmed => return self.confirm_restore(),
            Message::SnapshotRestoreCancelled => self.snapshots.pending_restore = None,
            Message::SnapshotSettingChanged(setting, index) => {
                setting.apply(&mut self.snapshots.settings, index);
            }
            Message::SnapshotSettingCustom(setting, value) => {
                setting.set_custom(&mut self.snapshots.settings, &value);
            }
            Message::SaveBtrbkConfig => return self.save_btrbk_config(),
            Message::SnapshotSelected(index) => self.select_snapshot(index),
            Message::SnapshotRemoveSelected => self.request_delete_selected(),
            Message::SnapshotRemoveAllRequested => self.request_delete_all(),
            Message::SnapshotRemoveSourceToggled(source) => self.toggle_remove_source(&source),
            Message::SnapshotDeleteConfirmed => return self.confirm_delete(),
            Message::SnapshotDeleteCancelled => self.snapshots.pending_delete = None,
            Message::InitBtrbkConfig => return self.init_btrbk_config(),
            Message::SnapshotActionFinished(epoch, action, result) => {
                return self.finish_snapshot_action(epoch, &action, result)
            }
            Message::UsersLoaded(epoch, result) => return self.finish_users(epoch, result),
            Message::RefreshUsers => return self.load_users(),
            Message::NewUserNameChanged(value) => self.users.new_name = value,
            Message::NewUserFullnameChanged(value) => self.users.new_fullname = value,
            Message::NewUserAdminToggled(value) => self.users.new_admin = value,
            Message::CreateUserRequested => return self.create_user(),
            Message::UserSelected(uid) => self.users.select(uid),
            Message::UserPasswordChanged(value) => self.users.password = value,
            Message::UserPasswordConfirmChanged(value) => self.users.password_confirm = value,
            Message::SetPasswordRequested(uid) => return self.set_user_password(uid),
            Message::UserGroupsChanged(value) => self.users.groups_input = value,
            Message::SetGroupsRequested(uid) => return self.set_user_groups(uid),
            Message::DeleteUserRequested(uid) => {
                self.users.pending_delete = self
                    .users
                    .users
                    .iter()
                    .find(|user| user.uid == uid)
                    .cloned();
            }
            Message::DeleteUserConfirmed => return self.confirm_delete_user(),
            Message::DeleteUserCancelled => self.users.pending_delete = None,
            Message::UsersActionFinished(epoch, label, result) => {
                return self.finish_users_action(epoch, &label, result)
            }
            Message::NiriLoaded(epoch, result) => return self.finish_niri(epoch, result),
            Message::RefreshNiri => return self.load_niri(),
            Message::NiriGapsChanged(value) => self.niri.gaps = value,
            Message::NiriGapsPreset(index) => {
                self.niri.gaps = ["", "0", "4", "8", "12", "16", "24", "32"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriCursorSizePreset(index) => {
                self.niri.cursor_size = ["", "16", "24", "32", "48", "64"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriKeyboardLayoutChanged(value) => self.niri.keyboard_layout = value,
            Message::NiriRepeatDelayChanged(value) => self.niri.repeat_delay = value,
            Message::NiriRepeatRateChanged(value) => self.niri.repeat_rate = value,
            Message::NiriTrackLayoutChanged(index) => {
                self.niri.track_layout = ["", "global", "window"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriNumlockToggled(value) => self.niri.numlock = value,
            Message::NiriTouchpadSpeedPreset(index) => {
                self.niri.touchpad_accel_speed = ["", "-50", "-25", "0", "25", "50"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriTouchpadProfileChanged(index) => {
                self.niri.touchpad_accel_profile = ["", "adaptive", "flat"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriMouseSpeedPreset(index) => {
                self.niri.mouse_accel_speed = ["", "-50", "-25", "0", "25", "50"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriMouseProfileChanged(index) => {
                self.niri.mouse_accel_profile = ["", "adaptive", "flat"]
                    .get(index)
                    .copied()
                    .unwrap_or_default()
                    .to_string();
            }
            Message::NiriMouseNaturalScrollToggled(value) => self.niri.mouse_natural_scroll = value,
            Message::NiriBorderWidthChanged(value) => self.niri.border_width = value,
            Message::NiriFocusRingWidthChanged(value) => self.niri.focus_ring_width = value,
            Message::NiriStrutChanged(edge, value) => match edge {
                StrutEdge::Left => self.niri.strut_left = value,
                StrutEdge::Right => self.niri.strut_right = value,
                StrutEdge::Top => self.niri.strut_top = value,
                StrutEdge::Bottom => self.niri.strut_bottom = value,
            },
            Message::NiriScreenshotPathChanged(value) => self.niri.screenshot_path = value,
            Message::NiriHotkeyOverlayToggled(value) => self.niri.hotkey_overlay_skip = value,
            Message::NiriOutputModeChanged(index, value) => {
                if let Some(output) = self.niri.outputs.get_mut(index) {
                    output.mode = (!value.trim().is_empty()).then_some(value);
                }
            }
            Message::NiriOutputPositionXChanged(index, value) => {
                if let Some(slot) = self.niri.output_position_x.get_mut(index) {
                    *slot = value;
                }
                update_output_position(&mut self.niri, index);
            }
            Message::NiriOutputPositionYChanged(index, value) => {
                if let Some(slot) = self.niri.output_position_y.get_mut(index) {
                    *slot = value;
                }
                update_output_position(&mut self.niri, index);
            }
            Message::NiriOutputScale(index, value) => {
                if let Some(output) = self.niri.outputs.get_mut(index) {
                    output.scale = ["", "100", "125", "150", "200"]
                        .get(value)
                        .and_then(|value| value.parse().ok());
                }
            }
            Message::NiriOutputTransform(index, value) => {
                if let Some(output) = self.niri.outputs.get_mut(index) {
                    output.transform = [
                        "",
                        "normal",
                        "90",
                        "180",
                        "270",
                        "flipped",
                        "flipped-90",
                        "flipped-180",
                        "flipped-270",
                    ]
                    .get(value)
                    .filter(|value| !value.is_empty())
                    .map(|value| (*value).to_string());
                }
            }
            Message::NiriOutputVrr(index, value) => {
                if let Some(output) = self.niri.outputs.get_mut(index) {
                    output.variable_refresh_rate = Some(value);
                }
            }
            Message::NiriOutputNameChanged(value) => self.niri.new_output = value,
            Message::NiriEnvNameChanged(index, value) => {
                if let Some(var) = self.niri.environment.get_mut(index) {
                    var.name = value;
                }
            }
            Message::NiriEnvValueChanged(index, value) => {
                if let Some(var) = self.niri.environment.get_mut(index) {
                    var.value = value;
                }
            }
            Message::NiriEnvAdd => {
                let name = self.niri.new_env_name.trim();
                if !name.is_empty() && !self.niri.environment.iter().any(|var| var.name == name) {
                    self.niri.environment.push(ursine_api::NiriEnvVar {
                        name: name.to_string(),
                        value: self.niri.new_env_value.trim().to_string(),
                    });
                    self.niri.new_env_name.clear();
                    self.niri.new_env_value.clear();
                }
            }
            Message::NiriEnvRemove(index) => {
                if index < self.niri.environment.len() {
                    self.niri.environment.remove(index);
                }
            }
            Message::NiriEnvNameInputChanged(value) => self.niri.new_env_name = value,
            Message::NiriEnvValueInputChanged(value) => self.niri.new_env_value = value,
            Message::NiriSpawnChanged(index, value) => {
                if let Some(spawn) = self.niri.spawn_text.get_mut(index) {
                    *spawn = value;
                    self.niri.spawn_dirty = true;
                }
            }
            Message::NiriSpawnAdd => {
                let value = self.niri.new_spawn.trim();
                if !value.is_empty() {
                    self.niri.spawn_text.push(value.to_string());
                    self.niri.new_spawn.clear();
                    self.niri.spawn_dirty = true;
                }
            }
            Message::NiriSpawnRemove(index) => {
                if index < self.niri.spawn_text.len() {
                    self.niri.spawn_text.remove(index);
                    self.niri.spawn_dirty = true;
                }
            }
            Message::NiriSpawnInputChanged(value) => self.niri.new_spawn = value,
            Message::NiriBindKeyChanged(index, value) => {
                if let Some(keybind) = self.niri.keybinds.get_mut(index) {
                    keybind.key = value;
                    self.niri.keybind_dirty = true;
                }
            }
            Message::NiriBindActionChanged(index, action) => {
                if let Some(choice) = self.niri.keybind_actions.get_mut(index) {
                    *choice = action;
                    if action < crate::niri::BIND_ACTIONS.len() {
                        if let Some(custom) = self.niri.keybind_custom.get_mut(index) {
                            custom.clear();
                        }
                    }
                    self.niri.keybind_dirty = true;
                }
            }
            Message::NiriBindCustomChanged(index, value) => {
                if let Some(custom) = self.niri.keybind_custom.get_mut(index) {
                    *custom = value;
                    self.niri.keybind_dirty = true;
                }
            }
            Message::NiriBindArgsChanged(index, value) => {
                if let Some(text) = self.niri.keybind_args.get_mut(index) {
                    *text = value;
                    self.niri.keybind_dirty = true;
                }
            }
            Message::NiriBindRemove(index) => {
                if index < self.niri.keybinds.len() {
                    self.niri.keybinds.remove(index);
                    self.niri.keybind_actions.remove(index);
                    self.niri.keybind_custom.remove(index);
                    self.niri.keybind_args.remove(index);
                    self.niri.keybind_dirty = true;
                }
            }
            Message::NiriNewBindKeyChanged(value) => self.niri.new_bind_key = value,
            Message::NiriNewBindActionChanged(value) => self.niri.new_bind_action = value,
            Message::NiriNewBindArgsChanged(value) => self.niri.new_bind_args = value,
            Message::NiriStartCapture(index) => {
                self.niri.capture = Some(index);
            }
            Message::NiriKeyCaptured(key) => {
                if let Some(index) = self.niri.capture.take() {
                    if let Some(bind) = self.niri.keybinds.get_mut(index) {
                        bind.key = key;
                        self.niri.keybind_dirty = true;
                    }
                }
            }
            Message::NiriBindAdd => {
                let key = self.niri.new_bind_key.trim();
                if !key.is_empty() {
                    self.niri.keybinds.push(ursine_api::NiriKeybind {
                        key: key.to_string(),
                        actions: vec![ursine_api::NiriBindAction {
                            name: crate::niri::BIND_ACTIONS
                                .get(self.niri.new_bind_action)
                                .copied()
                                .unwrap_or("spawn")
                                .to_string(),
                            args: Vec::new(),
                        }],
                    });
                    self.niri.keybind_actions.push(self.niri.new_bind_action);
                    self.niri.keybind_custom.push(String::new());
                    self.niri.keybind_args.push(self.niri.new_bind_args.clone());
                    self.niri.new_bind_key.clear();
                    self.niri.new_bind_args.clear();
                    self.niri.keybind_dirty = true;
                }
            }
            Message::NiriHotCornerToggled(index, value) => {
                if let Some(corner) = self.niri.hot_corners.get_mut(index) {
                    *corner = value;
                    self.niri.gesture_dirty = true;
                }
            }
            Message::NiriHotCornersOffToggled(value) => {
                self.niri.hot_corners_off = value;
                self.niri.gesture_dirty = true;
            }
            Message::NiriEdgeChanged(edge, field, value) => {
                self.niri.set_edge(edge, field, value);
                self.niri.gesture_dirty = true;
            }
            Message::NiriOutputAdd => {
                let name = self.niri.new_output.trim();
                if !name.is_empty() && !self.niri.outputs.iter().any(|output| output.name == name) {
                    self.niri.outputs.push(ursine_api::NiriOutput {
                        name: name.to_string(),
                        mode: None,
                        scale: None,
                        position: None,
                        transform: None,
                        variable_refresh_rate: None,
                    });
                    self.niri.output_position_x.push(String::new());
                    self.niri.output_position_y.push(String::new());
                    self.niri.new_output.clear();
                }
            }
            Message::NiriAnimationsToggled(value) => self.niri.animations_off = value,
            Message::NiriAnimationsSlowdownChanged(value) => {
                self.niri.animations_slowdown = value;
            }
            Message::NiriAnimationsOpenMsChanged(value) => {
                self.niri.animations_window_open_ms = value;
            }
            Message::NiriAnimationsOpenCurveChanged(value) => {
                self.niri.animations_window_open_curve = [
                    "",
                    "ease-out-quad",
                    "ease-out-cubic",
                    "ease-out-expo",
                    "linear",
                ]
                .get(value)
                .unwrap_or(&"")
                .to_string();
            }
            Message::NiriAnimationsCloseMsChanged(value) => {
                self.niri.animations_window_close_ms = value;
            }
            Message::NiriAnimationsCloseCurveChanged(value) => {
                self.niri.animations_window_close_curve = [
                    "",
                    "ease-out-quad",
                    "ease-out-cubic",
                    "ease-out-expo",
                    "linear",
                ]
                .get(value)
                .unwrap_or(&"")
                .to_string();
            }
            Message::NiriTapToggled(value) => self.niri.tap = value,
            Message::NiriNaturalScrollToggled(value) => self.niri.natural_scroll = value,
            Message::NiriDwtToggled(value) => self.niri.dwt = value,
            Message::NiriCursorSizeChanged(value) => self.niri.cursor_size = value,
            Message::NiriCursorThemeChanged(value) => self.niri.cursor_theme = value,
            Message::SaveNiriRequested => return self.save_niri(),
            Message::ValidateNiriRequested => return self.validate_niri(),
            Message::NiriSaveFinished(epoch, result) => {
                return self.finish_niri_save(epoch, result)
            }
            Message::NiriValidateFinished(epoch, result) => {
                return self.finish_niri_validate(epoch, result)
            }
            Message::BackHome => self.screen = Screen::Home,
            Message::StoreLoaded(epoch, scope, result) => {
                return self.finish_store(epoch, scope, result)
            }
            Message::RefreshStore => return self.load_store(),
            Message::StoreAsUserChanged(value) => self.store.set_target_user(value),
            Message::StoreSearchChanged(query) => self.store.search_query = query,
            Message::StoreSearchSubmitted => return self.search_store(),
            Message::StoreSearchRepoChanged(index) => {
                // Same list the view renders (single source).
                if let Some(name) = self.store.search_repo_names().get(index) {
                    self.store.search_repo.clone_from(name);
                }
            }
            Message::StoreReposLoaded(epoch, seq, result) => {
                return self.finish_store_repos(epoch, seq, result);
            }
            Message::StoreRepoNameChanged(value) => self.store.repo_name = value,
            Message::StoreRepoUrlChanged(value) => self.store.repo_url = value,
            Message::StoreRepoAdd => {
                let name = self.store.repo_name.trim().to_string();
                let url = self.store.repo_url.trim().to_string();
                if name.is_empty() || url.is_empty() {
                    self.store.error =
                        Some("Enter a repository name and a flake reference.".into());
                } else {
                    return self.store_repo_action(
                        "Registry entry added.",
                        client::nix_add_repository(
                            self.token(),
                            name,
                            url,
                            self.store.system,
                            self.store.current_scope().as_user(),
                        ),
                    );
                }
            }
            Message::StoreScopeChanged(index) => {
                let system = index == 0;
                if system != self.store.system {
                    self.store.system = system;
                    self.store.pending_repo_remove = None;
                    return self.load_store();
                }
            }
            Message::StoreUserPicked(index) => {
                let Some(user) = self.store.users.get(index).cloned() else {
                    return Task::none();
                };
                if user != self.store.as_user_input.trim() {
                    self.store.set_target_user(user);
                    return self.load_store();
                }
            }
            Message::StoreUsersLoaded(epoch, result) => {
                if epoch == self.epoch {
                    if let Ok(users) = result {
                        self.store.users = users;
                    }
                }
            }
            Message::StoreRepoRemoveRequested(name, system, source) => {
                self.store.pending_repo_remove = Some((name, system, source));
            }
            Message::StoreRepoRemoveConfirmed => {
                // Keep the pending row when a search is running: the
                // guard in store_repo_action must not eat the confirm.
                if self.store.action_busy || self.store.search_busy {
                    return Task::none();
                }
                if let Some((name, system, source)) = self.store.pending_repo_remove.take() {
                    return self.store_repo_action(
                        "Repository removed.",
                        client::nix_remove_repository(
                            self.token(),
                            name,
                            system,
                            source,
                            self.store.current_scope().as_user(),
                        ),
                    );
                }
            }
            Message::StoreRepoRemoveCancelled => self.store.pending_repo_remove = None,
            Message::StoreRepoFinished(epoch, label, result) => {
                return self.finish_store_repo(epoch, &label, result);
            }
            Message::StoreSearchLoaded(epoch, seq, scope, result) => {
                self.finish_store_search(epoch, seq, &scope, result);
            }
            Message::StoreInstallChanged(value) => self.store.install_input = value,
            Message::StoreFilterChanged(value) => {
                self.store.installed_filter = value;
                self.store.installed_page = 0;
            }
            Message::StoreRegexChanged(value) => {
                self.store.regex = value;
                self.store.pattern_result = None;
            }
            Message::StoreGenerationChanged(value) => self.store.generation_input = value,
            Message::StoreKeepChanged(value) => {
                // A different keep count needs its own preview.
                self.store.keep_input = value;
                self.store.prune_preview = None;
            }
            Message::StoreHistoryAgeChanged(value) => self.store.history_age = value,
            Message::StoreKeepPreset(index) => {
                self.store.keep_input = ["1", "3", "5", "10", "20"]
                    .get(index)
                    .copied()
                    .unwrap_or("5")
                    .to_string();
                self.store.prune_preview = None;
            }
            Message::StoreHistoryAgePreset(index) => {
                self.store.history_age = ["7d", "30d", "90d", "1y"]
                    .get(index)
                    .copied()
                    .unwrap_or("30d")
                    .to_string();
            }
            Message::StoreActionRequested(action) => return self.request_store_action(action),
            Message::StoreActionConfirmed => {
                if let Some(PendingStoreAction { action, scope }) = self.store.pending.clone() {
                    // Keep the pending action on a failed precondition: the
                    // dialog must survive so the user can retry it.
                    if !self.store.can_run(&action) {
                        self.store.error =
                            Some("Wait for the profile load to finish, then confirm again.".into());
                        return Task::none();
                    }
                    if action.uses_profile() && !scope.matches(self.store.target_user().as_deref())
                    {
                        self.store.error =
                            Some("Target user changed. Refresh and confirm again.".into());
                        return Task::none();
                    }
                    self.store.pending = None;
                    return self.run_store_action(action, scope);
                }
            }
            Message::StoreConfirmCancelled => self.store.pending = None,
            Message::StoreActionFinished(epoch, action, scope, result) => {
                return self.finish_store_action(epoch, &action, &scope, result)
            }
            Message::StoreRollbackRequested => return self.request_rollback(),
            Message::StoreDiffRequested => return self.request_diff(),
            Message::StorePrunePreview => return self.request_prune(true),
            Message::StorePruneApply => return self.request_prune(false),
            Message::StoreWipePreview => return self.request_wipe(true),
            Message::StoreWipeApply => return self.request_wipe(false),
            Message::StoreTick => {}
            Message::JobPolled(epoch, job_id, result) => {
                return self.job_polled(epoch, &job_id, result);
            }
            Message::JobClose => {
                self.job = None;
            }
            Message::SignOut => {
                self.sign_out();
                // Back on the login screen: focus the password again.
                self.login_focus_pending = true;
                return iced::widget::operation::focus::<Message>(self.login.password_id.clone());
            }
            Message::CopyText(value) => return iced::clipboard::write(value),
            Message::CopyJobOutput => {
                if let Some(job) = &self.job {
                    return iced::clipboard::write(job.buffer.clone());
                }
            }
            Message::WindowOpened(id) => {
                return Task::batch([
                    Self::check_window_maximized(id),
                    window::size(id).map(move |size| Message::WindowResized(id, size)),
                ]);
            }
            Message::ChildOpened(id, kind) => {
                self.windows.insert(id, kind);
                if self.opening_modal == Some(kind) {
                    self.opening_modal = None;
                }
                self.window_maximized.insert(id, false);
                return Self::check_window_maximized(id);
            }
            Message::WindowClosed(id) => return self.handle_window_closed(id),
            Message::WindowCloseRequested(id) | Message::HeaderClose(id) => {
                return self.request_window_close(id);
            }
            Message::WindowResized(id, size) => {
                let mut task = Task::none();
                if self.main_window == Some(id) {
                    self.main_window_width = size.width;
                    ui::set_window_width(size.width);
                    if self.session.is_none() && self.login_focus_pending {
                        self.login_focus_pending = false;
                        task = iced::widget::operation::focus::<Message>(
                            self.login.password_id.clone(),
                        );
                    }
                }
                return Task::batch([task, Self::check_window_maximized(id)]);
            }
            Message::WindowFocused(id) => {
                let mut tasks = vec![
                    self.refresh_appearance(),
                    Self::check_window_maximized(id),
                    window::size(id).map(move |size| Message::WindowResized(id, size)),
                ];
                if self.session.is_none() && self.login_focus_pending {
                    self.login_focus_pending = false;
                    tasks.push(iced::widget::operation::focus::<Message>(
                        self.login.password_id.clone(),
                    ));
                }
                return Task::batch(tasks);
            }
            Message::WindowMaximizedLoaded { window, maximized } => {
                self.window_maximized.insert(window, maximized);
            }
            Message::HeaderDrag(id) => return window::drag(id),
            Message::HeaderMinimize(id) => return window::minimize(id, true),
            Message::HeaderMaximize(id) => return self.toggle_window_maximized(id),
            Message::RefreshSystemAppearance => return self.refresh_appearance(),
            Message::SystemAppearanceLoaded {
                generation,
                appearance,
            } => return self.handle_appearance_loaded(generation, *appearance),
        }
        Task::none()
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        let mut subscriptions = vec![
            window::close_events().map(Message::WindowClosed),
            window::close_requests().map(Message::WindowCloseRequested),
            window::events().filter_map(|(id, event)| match event {
                window::Event::Focused => Some(Message::WindowFocused(id)),
                window::Event::Resized(size) | window::Event::Opened { size, .. } => {
                    Some(Message::WindowResized(id, size))
                }
                _ => None,
            }),
        ];
        if self.store.action_busy {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::StoreTick),
            );
        }
        if self.screen == Screen::Printers {
            // Live job progress: the queued/processing states change
            // without user input, so the page re-reads while visible.
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(3)).map(|_| Message::PrintersTick),
            );
        }
        if self.screen == Screen::Niri && self.niri.capture.is_some() {
            subscriptions.push(iced::event::listen_with(niri_key_message));
        }
        iced::Subscription::batch(subscriptions)
    }

    #[allow(clippy::unnecessary_wraps)] // iced daemon theme callback
    fn theme(&self, _window: window::Id) -> Option<Theme> {
        Some(self.resolved_theme.clone())
    }

    fn window_title(&self, window_id: window::Id) -> String {
        match self.windows.get(&window_id) {
            Some(WindowKind::Main) | None => "Ursine".to_string(),
            Some(WindowKind::Confirm) => "Confirm".to_string(),
            Some(WindowKind::Job) => self
                .job
                .as_ref()
                .map_or_else(|| "Job output".to_string(), |job| job.label.clone()),
            Some(WindowKind::Browser(BrowserKind::PackageList | BrowserKind::StoreList)) => {
                "Installed packages".to_string()
            }
            Some(WindowKind::Browser(BrowserKind::PackageSearch | BrowserKind::StoreSearch)) => {
                "Search results".to_string()
            }
            Some(WindowKind::Browser(BrowserKind::Generations)) => "Generations".to_string(),
        }
    }

    fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        let kind = self
            .windows
            .get(&window_id)
            .copied()
            .unwrap_or(WindowKind::Main);
        let body: Element<'_, Message> = match kind {
            WindowKind::Main => self.view_main(),
            WindowKind::Confirm => self.view_confirm_window(),
            WindowKind::Job => self.view_job_window(),
            WindowKind::Browser(browser) => self.view_browser_window(browser),
        };
        let maximized = self
            .window_maximized
            .get(&window_id)
            .copied()
            .unwrap_or(false);
        let header = HeaderBar::new(
            self.window_title(window_id),
            window_id,
            self.system_appearance.buttons.clone(),
        )
        .maximized(maximized)
        .minimize_tooltip("Minimize")
        .maximize_tooltip("Maximize")
        .restore_tooltip("Restore")
        .close_tooltip("Close")
        .on_drag(Message::HeaderDrag(window_id))
        .on_minimize(Message::HeaderMinimize(window_id))
        .on_maximize(Message::HeaderMaximize(window_id))
        .on_close(Message::HeaderClose(window_id))
        .view();
        let body: Element<'_, Message> = if kind == WindowKind::Main {
            body
        } else {
            container(body)
                .width(Fill)
                .height(Fill)
                .style(theme::content_card)
                .into()
        };
        container(column![header, container(body).width(Fill).height(Fill)])
            .width(Fill)
            .height(Fill)
            .style(theme::window_background_style)
            .into()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let Some(session) = self.session.as_ref() else {
            return container(self.login.view())
                .width(Fill)
                .height(Fill)
                .padding(24)
                .into();
        };
        let content = match self.screen {
            Screen::Home => self.home.view(
                session.expires_in_secs,
                self.settings.config.as_ref().map(|config| &config.modules),
            ),
            Screen::Settings => {
                self.settings
                    .view(&self.home.caps, self.home.busy, self.home.error.as_deref())
            }
            Screen::Packages => self.package_manager_view(),
            Screen::Snapshots => self.snapshots.view(),
            Screen::Users => self.users.view(),
            Screen::Niri => self.niri.view(),
            Screen::Printers => self.printers.view(),
            Screen::Scanners => self.scanners.view(),
            Screen::Firewall => self.firewall.view(),
            Screen::Services => self.services.view(),
            Screen::Disks => self.disks.view(),
            Screen::Bluetooth => self.bluetooth.view(),
            Screen::Network => self.network.view(),
            Screen::Theming => self.theming.view(),
            Screen::Logs => self.logs.view(),
            Screen::Tracee => self.tracee.view(),
            Screen::Crontab => self.crontab.view(),
            Screen::Booster => self.booster.view(),
            Screen::Apparmor => self.apparmor.view(),
            Screen::Auditd => self.auditd.view(),
            Screen::Fail2ban => self.fail2ban.view(),
            Screen::Aide => self.aide.view(),
            Screen::Lynis => self.lynis.view(),
        };
        let mode = self.layout_mode();
        let padding = ui::content_padding(mode);
        let navigation = if mode == LayoutMode::Wide {
            self.view_sidebar()
        } else {
            self.view_rail()
        };
        let page = container(content)
            .width(Fill)
            .max_width(ui::CONTENT_MAX_WIDTH)
            .style(theme::content_card);
        let centered = container(page).width(Fill).align_x(Alignment::Center);
        let body = scrollable(container(centered).padding(padding).width(Fill))
            .height(Fill)
            .width(Fill);
        row![navigation, body].width(Fill).height(Fill).into()
    }

    fn view_confirm_window(&self) -> Element<'_, Message> {
        self.confirm_body().map_or_else(
            || text("").into(),
            |body| {
                scrollable(container(body).width(Fill))
                    .height(Fill)
                    .width(Fill)
                    .into()
            },
        )
    }

    fn view_job_window(&self) -> Element<'_, Message> {
        self.job.as_ref().map_or_else(
            || text("").into(),
            |job| {
                scrollable(
                    container(crate::package_ui::progress_dialog(
                        job.label.clone(),
                        job_panel(job),
                    ))
                    .width(Fill),
                )
                .height(Fill)
                .width(Fill)
                .into()
            },
        )
    }

    fn view_browser_window(&self, kind: BrowserKind) -> Element<'_, Message> {
        self.browser_body(kind).map_or_else(
            || text("").into(),
            |body| container(body).padding(12).width(Fill).height(Fill).into(),
        )
    }

    fn layout_mode(&self) -> LayoutMode {
        ui::layout_mode_for_width(self.main_window_width)
    }

    fn is_compact(&self) -> bool {
        self.layout_mode() == LayoutMode::Narrow
    }

    fn check_window_maximized(id: window::Id) -> Task<Message> {
        window::is_maximized(id).map(move |maximized| Message::WindowMaximizedLoaded {
            window: id,
            maximized,
        })
    }

    fn toggle_window_maximized(&mut self, id: window::Id) -> Task<Message> {
        let maximized = !self.window_maximized.get(&id).copied().unwrap_or(false);
        self.window_maximized.insert(id, maximized);
        window::maximize(id, maximized)
    }

    fn request_window_close(&mut self, id: window::Id) -> Task<Message> {
        let Some(kind) = self.windows.get(&id).copied() else {
            return Task::none();
        };
        match kind {
            WindowKind::Main => window::close(id),
            WindowKind::Confirm => {
                let cancel = self
                    .active_confirm_cancel()
                    .map_or_else(Task::none, |message| self.handle_message(message));
                Task::batch([window::close(id), cancel])
            }
            WindowKind::Job => {
                let complete = self
                    .job
                    .as_ref()
                    .is_some_and(|job| job.status == JobStatus::Done || job.detached);
                if !complete {
                    return Task::none();
                }
                self.job = None;
                window::close(id)
            }
            WindowKind::Browser(kind) => {
                let close = Self::browser_close_message(kind);
                self.handle_message(close)
            }
        }
    }

    fn handle_window_closed(&mut self, id: window::Id) -> Task<Message> {
        let removed = self.windows.remove(&id);
        self.window_maximized.remove(&id);
        if self.main_window == Some(id) {
            self.main_window = None;
            return iced::exit();
        }
        match removed {
            Some(WindowKind::Confirm) => self
                .active_confirm_cancel()
                .map_or_else(Task::none, |message| self.handle_message(message)),
            Some(WindowKind::Job) => {
                let complete = self
                    .job
                    .as_ref()
                    .is_some_and(|job| job.status == JobStatus::Done || job.detached);
                if complete {
                    self.job = None;
                }
                Task::none()
            }
            Some(WindowKind::Browser(kind)) => {
                let message = Self::browser_close_message(kind);
                self.handle_message(message)
            }
            Some(WindowKind::Main) | None => Task::none(),
        }
    }

    fn browser_close_message(kind: BrowserKind) -> Message {
        match kind {
            BrowserKind::PackageList => Message::PackageListBrowserClose,
            BrowserKind::PackageSearch => Message::PackageSearchClose,
            BrowserKind::StoreList => Message::StoreListBrowserClose,
            BrowserKind::StoreSearch => Message::StoreSearchClose,
            BrowserKind::Generations => Message::StoreGenerationsBrowserClose,
        }
    }

    fn desired_browser_kind(&self) -> Option<BrowserKind> {
        if self.screen != Screen::Packages {
            return None;
        }
        match self.package_tab {
            PackageTab::Nix => {
                if self.store.list_browser {
                    return Some(BrowserKind::StoreList);
                }
                if self.store.generations_browser && !self.store.generations.is_empty() {
                    return Some(BrowserKind::Generations);
                }
                if self.store.search_open {
                    return Some(BrowserKind::StoreSearch);
                }
            }
            PackageTab::Apk => {
                if self.packages.list_browser && self.packages.kind == Some(PackageKind::Apk) {
                    return Some(BrowserKind::PackageList);
                }
                if self.packages.search_open && self.packages.kind == Some(PackageKind::Apk) {
                    return Some(BrowserKind::PackageSearch);
                }
            }
            PackageTab::Flatpak => {
                if self.packages.list_browser && self.packages.kind == Some(PackageKind::Flatpak) {
                    return Some(BrowserKind::PackageList);
                }
                if self.packages.search_open && self.packages.kind == Some(PackageKind::Flatpak) {
                    return Some(BrowserKind::PackageSearch);
                }
            }
        }
        None
    }

    fn has_other_confirm(&self) -> bool {
        self.apparmor.pending_confirm().is_some()
            || self.aide.pending_confirm().is_some()
            || self.booster.pending_confirm().is_some()
            || self.crontab.pending_confirm().is_some()
            || self.fail2ban.pending_confirm().is_some()
            || self.disks.pending_confirm().is_some()
            || self.firewall.pending_confirm().is_some()
            || self.network.pending_confirm().is_some()
            || self.printers.pending_confirm().is_some()
            || self.scanners.pending_confirm().is_some()
            || self.services.pending_confirm().is_some()
            || self.snapshots.pending_confirm().is_some()
            || self.theming.pending_confirm().is_some()
            || self.theming.pending_wallpaper_confirm().is_some()
            || self.users.pending_confirm().is_some()
    }

    fn desired_modal(&self) -> Option<WindowKind> {
        self.session.as_ref()?;
        let package_confirm = match self.package_tab {
            PackageTab::Nix => self.store.has_pending_confirmation(),
            PackageTab::Apk | PackageTab::Flatpak => self.packages.has_pending_confirmation(),
        };
        if package_confirm || self.has_other_confirm() {
            return Some(WindowKind::Confirm);
        }
        if self.job.is_some() {
            return Some(WindowKind::Job);
        }
        self.desired_browser_kind().map(WindowKind::Browser)
    }

    fn sync_windows(&mut self) -> Task<Message> {
        let desired = self.desired_modal();
        let mut tasks = Vec::new();
        let existing = self
            .windows
            .iter()
            .find(|(_, kind)| **kind != WindowKind::Main)
            .map(|(id, kind)| (*id, *kind));
        if let Some((id, kind)) = existing {
            if Some(kind) != desired {
                tasks.push(window::close(id));
                self.windows.remove(&id);
                self.window_maximized.remove(&id);
                if self.opening_modal == Some(kind) {
                    self.opening_modal = None;
                }
            }
        }
        if let Some(kind) = desired {
            let already_open = self.windows.values().any(|open| *open == kind);
            if !already_open && self.opening_modal != Some(kind) {
                self.opening_modal = Some(kind);
                let size = match kind {
                    WindowKind::Confirm => (520.0, 360.0),
                    WindowKind::Job => (700.0, 480.0),
                    WindowKind::Browser(_) => (900.0, 620.0),
                    WindowKind::Main => (ui::MAIN_WINDOW_WIDTH, ui::MAIN_WINDOW_HEIGHT),
                };
                let (_, open) = window::open(child_window_settings(&self.system_appearance, size));
                tasks.push(open.map(move |id| Message::ChildOpened(id, kind)));
            }
        }
        Task::batch(tasks)
    }

    fn refresh_appearance(&mut self) -> Task<Message> {
        let fingerprint = appearance_fingerprint();
        if fingerprint.is_some() && fingerprint == self.appearance_fingerprint {
            return Task::none();
        }
        self.appearance_fingerprint = fingerprint;
        self.appearance_generation = self.appearance_generation.wrapping_add(1);
        let generation = self.appearance_generation;
        Task::future(async move {
            let appearance = read_system_appearance();
            Message::SystemAppearanceLoaded {
                generation,
                appearance: Box::new(appearance),
            }
        })
    }

    fn handle_appearance_loaded(
        &mut self,
        generation: u64,
        appearance: Gtk4Appearance,
    ) -> Task<Message> {
        if generation != self.appearance_generation {
            return Task::none();
        }
        if appearance != self.system_appearance {
            self.resolved_theme = theme::theme_for_appearance(&appearance);
            self.system_appearance = appearance;
        }
        Task::none()
    }

    fn active_confirm_cancel(&self) -> Option<Message> {
        self.session.as_ref()?;
        let compact = self.is_compact();
        let updates_auto = self
            .settings
            .config
            .as_ref()
            .map_or_else(UpdatesAuto::default, |config| config.updates);
        let package_cancel = match self.package_tab {
            PackageTab::Nix => self
                .store
                .vm(updates_auto.nix, compact)
                .confirms
                .into_iter()
                .next()
                .map(|confirm| confirm.cancel),
            PackageTab::Apk => self
                .packages
                .vm(PackageKind::Apk, updates_auto, compact)
                .confirms
                .into_iter()
                .next()
                .map(|confirm| confirm.cancel),
            PackageTab::Flatpak => self
                .packages
                .vm(PackageKind::Flatpak, updates_auto, compact)
                .confirms
                .into_iter()
                .next()
                .map(|confirm| confirm.cancel),
        };
        if package_cancel.is_some() {
            return package_cancel;
        }
        self.apparmor
            .pending_confirm()
            .or_else(|| self.aide.pending_confirm())
            .or_else(|| self.booster.pending_confirm())
            .or_else(|| self.crontab.pending_confirm())
            .or_else(|| self.fail2ban.pending_confirm())
            .or_else(|| self.disks.pending_confirm())
            .or_else(|| self.firewall.pending_confirm())
            .or_else(|| self.network.pending_confirm())
            .or_else(|| self.printers.pending_confirm())
            .or_else(|| self.scanners.pending_confirm())
            .or_else(|| self.services.pending_confirm())
            .or_else(|| self.snapshots.pending_confirm())
            .or_else(|| self.theming.pending_confirm())
            .or_else(|| self.theming.pending_wallpaper_confirm())
            .or_else(|| self.users.pending_confirm())
            .map(|confirm| confirm.cancel)
    }
}

impl App {
    fn confirm_body(&self) -> Option<Element<'_, Message>> {
        self.session.as_ref()?;
        let compact = self.is_compact();
        let updates_auto = self
            .settings
            .config
            .as_ref()
            .map_or_else(UpdatesAuto::default, |config| config.updates);
        let confirms = match self.package_tab {
            PackageTab::Nix => self.store.vm(updates_auto.nix, compact).confirms,
            PackageTab::Apk => {
                self.packages
                    .vm(PackageKind::Apk, updates_auto, compact)
                    .confirms
            }
            PackageTab::Flatpak => {
                self.packages
                    .vm(PackageKind::Flatpak, updates_auto, compact)
                    .confirms
            }
        };
        if !confirms.is_empty() {
            return Some(crate::package_ui::confirm_dialog(confirms));
        }
        let other = self
            .apparmor
            .pending_confirm()
            .or_else(|| self.aide.pending_confirm())
            .or_else(|| self.booster.pending_confirm())
            .or_else(|| self.crontab.pending_confirm())
            .or_else(|| self.fail2ban.pending_confirm())
            .or_else(|| self.disks.pending_confirm())
            .or_else(|| self.firewall.pending_confirm())
            .or_else(|| self.network.pending_confirm())
            .or_else(|| self.printers.pending_confirm())
            .or_else(|| self.scanners.pending_confirm())
            .or_else(|| self.services.pending_confirm())
            .or_else(|| self.snapshots.pending_confirm())
            .or_else(|| self.theming.pending_confirm())
            .or_else(|| self.theming.pending_wallpaper_confirm())
            .or_else(|| self.users.pending_confirm());
        other.map(|confirm| crate::package_ui::confirm_dialog(vec![confirm]))
    }

    fn browser_body(&self, kind: BrowserKind) -> Option<Element<'_, Message>> {
        let compact = self.is_compact();
        let updates_auto = self
            .settings
            .config
            .as_ref()
            .map_or_else(UpdatesAuto::default, |config| config.updates);
        match kind {
            BrowserKind::StoreList => {
                if !self.store.list_browser {
                    return None;
                }
                let vm = self.store.vm(updates_auto.nix, compact);
                Some(crate::package_ui::list_dialog(
                    vm.list,
                    Message::StoreListBrowserClose,
                ))
            }
            BrowserKind::Generations => {
                if !self.store.generations_browser {
                    return None;
                }
                let generations = self.store.vm(updates_auto.nix, compact).generations?;
                Some(crate::package_ui::generations_dialog(
                    generations,
                    Message::StoreGenerationsBrowserClose,
                ))
            }
            BrowserKind::StoreSearch => {
                if !self.store.search_open {
                    return None;
                }
                let list = self.store.vm(updates_auto.nix, compact).search_list?;
                Some(crate::package_ui::list_dialog(
                    list,
                    Message::StoreSearchClose,
                ))
            }
            BrowserKind::PackageList => {
                if !self.packages.list_browser {
                    return None;
                }
                let package_kind = self.packages.kind?;
                let vm = self.packages.vm(package_kind, updates_auto, compact);
                Some(crate::package_ui::list_dialog(
                    vm.list,
                    Message::PackageListBrowserClose,
                ))
            }
            BrowserKind::PackageSearch => {
                if !self.packages.search_open {
                    return None;
                }
                let package_kind = self.packages.kind?;
                let list = self
                    .packages
                    .vm(package_kind, updates_auto, compact)
                    .search_list?;
                Some(crate::package_ui::list_dialog(
                    list,
                    Message::PackageSearchClose,
                ))
            }
        }
    }
}

impl App {
    fn load_snapshots(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.snapshots.busy {
            return Task::none();
        }
        self.snapshots.busy = true;
        self.snapshots.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::SnapshotsLoaded(epoch, client::snapshot_page(token).await.map(Box::new))
        })
    }

    fn finish_snapshots(
        &mut self,
        epoch: u64,
        result: Result<Box<client::SnapshotPage>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.snapshots.busy = false;
        match result {
            Ok(page) => self.snapshots.apply(*page),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.snapshots.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn create_snapshot(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.snapshots.action_busy {
            return Task::none();
        }
        let section = self.snapshots.section.trim();
        let section = (!section.is_empty()).then(|| section.to_string());
        self.snapshots.action_busy = true;
        self.snapshots.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::create_snapshot(token, section.clone()).await;
            Message::SnapshotActionFinished(epoch, SnapAction::Create(section), result)
        })
    }

    fn preview_restore(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.snapshots.action_busy {
            return Task::none();
        }
        let snapshot = self.snapshots.restore_snapshot.trim().to_string();
        let target = self.snapshots.restore_target.trim().to_string();
        if snapshot.is_empty() || target.is_empty() {
            self.snapshots.error = Some("Enter snapshot and target paths.".into());
            return Task::none();
        }
        self.snapshots.action_busy = true;
        self.snapshots.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result =
                client::restore_snapshot(token, snapshot.clone(), target.clone(), true).await;
            Message::SnapshotRestorePreviewed(epoch, snapshot, target, result)
        })
    }

    fn finish_restore_preview(
        &mut self,
        epoch: u64,
        snapshot: String,
        target: String,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.snapshots.action_busy = false;
        match result {
            Ok(value) => {
                self.snapshots.pending_restore = Some((snapshot, target));
                self.snapshots.action_message = Some(format!(
                    "Preview: {}",
                    value
                        .get("command")
                        .and_then(|v| v.as_str())
                        .unwrap_or("restore ready")
                ));
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.snapshots.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn confirm_restore(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some((snapshot, target)) = self.snapshots.pending_restore.take() else {
            return Task::none();
        };
        self.snapshots.action_busy = true;
        let token = session.token.clone();
        let epoch = self.epoch;
        let action = SnapAction::Restore {
            snapshot: snapshot.clone(),
            target: target.clone(),
            dry_run: false,
        };
        Task::future(async move {
            let result = client::restore_snapshot(token, snapshot, target, false).await;
            Message::SnapshotActionFinished(epoch, action, result)
        })
    }

    fn init_btrbk_config(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.snapshots.action_busy {
            return Task::none();
        }
        self.snapshots.action_busy = true;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::init_btrbk_config(token)
                .await
                .map(|config| serde_json::json!({"path": config.path, "exists": config.exists}));
            Message::SnapshotActionFinished(epoch, SnapAction::InitConfig, result)
        })
    }

    fn save_btrbk_config(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.snapshots.action_busy {
            return Task::none();
        }
        self.snapshots.action_busy = true;
        let token = session.token.clone();
        let epoch = self.epoch;
        let settings = self.snapshots.settings.clone();
        Task::future(async move {
            let result = client::set_btrbk_config(token, settings)
                .await
                .map(|config| serde_json::json!({"path": config.path, "exists": config.exists}));
            Message::SnapshotActionFinished(epoch, SnapAction::SetConfig, result)
        })
    }

    fn select_snapshot(&mut self, index: usize) {
        let Some(snapshot) = self.snapshots.snapshots.get(index) else {
            return;
        };
        self.snapshots.selected_snapshot = Some(index);
        self.snapshots.restore_snapshot = snapshot.snapshot_subvolume.clone();
        self.snapshots.restore_target = snapshot.source_subvolume.clone();
    }

    fn request_delete_selected(&mut self) {
        let Some(index) = self.snapshots.selected_snapshot else {
            self.snapshots.error = Some("Select a snapshot first.".into());
            return;
        };
        let Some(snapshot) = self.snapshots.snapshots.get(index) else {
            self.snapshots.error = Some("Selected snapshot is no longer available.".into());
            return;
        };
        if self.snapshots.action_busy {
            return;
        }
        self.snapshots.pending_delete = Some(vec![snapshot.snapshot_subvolume.clone()]);
    }

    fn request_delete_all(&mut self) {
        if self.snapshots.action_busy {
            return;
        }
        let paths: Vec<String> = self
            .snapshots
            .snapshots
            .iter()
            .filter(|snapshot| {
                self.snapshots.remove_sources.is_empty()
                    || self
                        .snapshots
                        .remove_sources
                        .contains(&snapshot.source_subvolume)
            })
            .map(|snapshot| snapshot.snapshot_subvolume.clone())
            .collect();
        if paths.is_empty() {
            self.snapshots.error = Some("No snapshots match the selected sources.".into());
            return;
        }
        self.snapshots.pending_delete = Some(paths);
    }

    fn toggle_remove_source(&mut self, source: &str) {
        if let Some(index) = self
            .snapshots
            .remove_sources
            .iter()
            .position(|value| value == source)
        {
            self.snapshots.remove_sources.remove(index);
        } else {
            self.snapshots.remove_sources.push(source.to_string());
        }
    }

    fn confirm_delete(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(paths) = self.snapshots.pending_delete.take() else {
            return Task::none();
        };
        self.snapshots.action_busy = true;
        let token = session.token.clone();
        let epoch = self.epoch;
        let action_paths = paths.clone();
        Task::future(async move {
            let mut deleted = Vec::new();
            for path in paths {
                match client::delete_snapshot(token.clone(), path.clone()).await {
                    Ok(_) => deleted.push(path),
                    Err(error) => {
                        return Message::SnapshotActionFinished(
                            epoch,
                            SnapAction::Delete(action_paths),
                            Err(error),
                        );
                    }
                }
            }
            Message::SnapshotActionFinished(
                epoch,
                SnapAction::Delete(action_paths),
                Ok(serde_json::json!({"deleted": deleted})),
            )
        })
    }

    fn finish_snapshot_action(
        &mut self,
        epoch: u64,
        action: &SnapAction,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.snapshots.action_busy = false;
        match result {
            Ok(_) => {
                self.snapshots.action_message = Some(match action {
                    SnapAction::Create(_) => "Snapshot created.".into(),
                    SnapAction::Restore { .. } => "Restore completed.".into(),
                    SnapAction::Delete(paths) => format!("Deleted {} snapshot(s).", paths.len()),
                    SnapAction::InitConfig => "btrbk configuration created.".into(),
                    SnapAction::SetConfig => "btrbk configuration saved.".into(),
                });
                self.snapshots.error = None;
                return self.load_snapshots();
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.snapshots.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_users(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.users.busy || self.users.action_busy {
            return Task::none();
        }
        self.users.busy = true;
        self.users.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::UsersLoaded(epoch, client::users_page(token).await) })
    }

    fn finish_users(
        &mut self,
        epoch: u64,
        result: Result<client::UsersPage, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.users.busy = false;
        match result {
            Ok(page) => self.users.apply(page.users, page.groups),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.users.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn create_user(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.users.action_busy {
            return Task::none();
        }
        let name = self.users.new_name.trim().to_string();
        let fullname = self.users.new_fullname.trim().to_string();
        if name.is_empty() {
            self.users.error = Some("Enter a user name.".into());
            return Task::none();
        }
        self.users.action_busy = true;
        self.users.error = None;
        let admin = self.users.new_admin;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::create_user(token, name, fullname, admin).await;
            Message::UsersActionFinished(epoch, "created".into(), result)
        })
    }

    fn set_user_password(&mut self, uid: u32) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.users.action_busy {
            return Task::none();
        }
        if self.users.password.is_empty() {
            self.users.error = Some("Enter a new password.".into());
            return Task::none();
        }
        if self.users.password != self.users.password_confirm {
            self.users.error = Some("Passwords do not match.".into());
            return Task::none();
        }
        self.users.action_busy = true;
        self.users.error = None;
        let password = self.users.password.clone();
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::set_password(token, uid, password).await;
            Message::UsersActionFinished(epoch, "password_set".into(), result)
        })
    }

    fn set_user_groups(&mut self, uid: u32) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.users.action_busy {
            return Task::none();
        }
        let mut groups = Vec::new();
        for group in self.users.groups_input.split(',') {
            let group = group.trim();
            if !group.is_empty() && !groups.iter().any(|known: &String| known == group) {
                groups.push(group.to_string());
            }
        }
        self.users.action_busy = true;
        self.users.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::set_groups(token, uid, groups).await;
            Message::UsersActionFinished(epoch, "groups_set".into(), result)
        })
    }

    fn confirm_delete_user(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(user) = self.users.pending_delete.take() else {
            return Task::none();
        };
        self.users.action_busy = true;
        self.users.error = None;
        let uid = user.uid;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::delete_user(token, uid, true).await;
            Message::UsersActionFinished(epoch, "deleted".into(), result)
        })
    }

    fn finish_users_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.users.action_busy = false;
        match result {
            Ok(_) => {
                self.users.error = None;
                self.users.message = Some(label.to_string());
                match label {
                    "created" => {
                        self.users.new_name.clear();
                        self.users.new_fullname.clear();
                        self.users.new_admin = false;
                    }
                    "password_set" => {
                        self.users.password.clear();
                        self.users.password_confirm.clear();
                    }
                    "deleted" => {
                        self.users.selected = None;
                        self.users.groups_input.clear();
                    }
                    _ => {}
                }
                return self.load_users();
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.users.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_niri(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.niri.busy || self.niri.action_busy {
            return Task::none();
        }
        self.niri.busy = true;
        self.niri.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::NiriLoaded(epoch, client::get_niri_config(token).await) },
        )
    }

    fn finish_niri(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::NiriConfigView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.niri.busy = false;
        match result {
            Ok(view) => self.niri.apply(view),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.niri.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn save_niri(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.niri.action_busy {
            return Task::none();
        }
        let sections = match self.niri.sections() {
            Ok(sections) => sections,
            Err(error) => {
                self.niri.error = Some(error);
                return Task::none();
            }
        };
        self.niri.action_busy = true;
        self.niri.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let mut last = None;
            for (section, value) in sections {
                match client::set_niri_section(token.clone(), section, value).await {
                    Ok(view) => last = Some(view),
                    Err(error) => return Message::NiriSaveFinished(epoch, Err(error)),
                }
            }
            let result = last.ok_or_else(|| ApiError::internal("no niri sections applied"));
            Message::NiriSaveFinished(epoch, result)
        })
    }

    fn validate_niri(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.niri.action_busy {
            return Task::none();
        }
        self.niri.action_busy = true;
        self.niri.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::NiriValidateFinished(epoch, client::validate_niri_config(token, None).await)
        })
    }

    fn finish_niri_save(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::NiriConfigView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.niri.action_busy = false;
        match result {
            Ok(view) => {
                self.niri.apply(view);
                self.niri.message = Some("niri config validated and saved.".into());
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.niri.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_niri_validate(
        &mut self,
        epoch: u64,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.niri.action_busy = false;
        match result {
            Ok(value) => {
                if value.get("valid").and_then(serde_json::Value::as_bool) == Some(true) {
                    self.niri.message = Some("niri accepts the current configuration.".into());
                    self.niri.error = None;
                } else {
                    self.niri.error = Some(niri_validate_detail(&value));
                }
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.niri.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn open_package_tab(&mut self, tab: PackageTab) -> Task<Message> {
        self.screen = Screen::Packages;
        self.package_tab = tab;
        // Browsers never survive a tab switch (the modal normally
        // blocks the switcher; this keeps the flags honest anyway).
        self.packages.list_browser = false;
        self.store.list_browser = false;
        self.store.generations_browser = false;
        // Search dialogs are per-tab too.
        self.packages.search_open = false;
        self.store.search_open = false;
        match tab {
            PackageTab::Nix => self.load_store(),
            PackageTab::Apk => {
                self.packages.open(PackageKind::Apk);
                self.load_packages(PackageKind::Apk)
            }
            PackageTab::Flatpak => {
                self.packages.open(PackageKind::Flatpak);
                self.load_packages(PackageKind::Flatpak)
            }
        }
    }

    fn load_package_tab(&mut self) -> Task<Message> {
        match self.package_tab {
            PackageTab::Nix => self.load_store(),
            PackageTab::Apk => self.load_packages(PackageKind::Apk),
            PackageTab::Flatpak => self.load_packages(PackageKind::Flatpak),
        }
    }

    fn package_manager_view(&self) -> Element<'_, Message> {
        let updates_auto = self
            .settings
            .config
            .as_ref()
            .map_or_else(UpdatesAuto::default, |config| config.updates);

        let tab = |target: PackageTab, label: &'static str, available: bool| {
            let selected = self.package_tab == target;
            let mut widget = if selected {
                button::suggested(label)
            } else {
                button::text(label)
            };
            if !selected && available {
                widget = widget.on_press(Message::PackageTabChanged(target));
            }
            widget.into()
        };
        let tabs = row(vec![
            tab(PackageTab::Nix, "Nix", self.cap_available(Capability::Nix)),
            tab(PackageTab::Apk, "APK", self.cap_available(Capability::Apk)),
            tab(
                PackageTab::Flatpak,
                "Flatpak",
                self.cap_available(Capability::Flatpak),
            ),
        ])
        .spacing(8);
        let content = match self.package_tab {
            PackageTab::Nix => self.store.view(updates_auto.nix, self.is_compact()),
            PackageTab::Apk | PackageTab::Flatpak => {
                self.packages.view(updates_auto, self.is_compact())
            }
        };
        // The job output lives in its own modal (Application::dialog).
        column(vec![tabs.into(), content]).spacing(12).into()
    }

    fn load_packages(&mut self, kind: PackageKind) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.busy || self.packages.action_busy {
            return Task::none();
        }
        self.packages.busy = true;
        self.packages.search_busy = false;
        self.packages.installed_page = 0;
        self.packages.error = None;
        // A fresh load invalidates the previous count until the check
        // (automatic when the preference is on) completes.
        // Reload supersedes any in-flight check: bump the generation so
        // its reply is dropped instead of landing on the new state.
        self.packages.updates_seq = self.packages.updates_seq.wrapping_add(1);
        let seq = self.packages.updates_seq;
        self.packages.updates_checked = false;
        self.packages.updates_checking = false;
        let auto = self
            .settings
            .config
            .as_ref()
            .map_or_else(UpdatesAuto::default, |config| config.updates);
        let token = session.token.clone();
        let epoch = self.epoch;
        let system = self.packages.system;
        if kind == PackageKind::Apk {
            let list_token = token.clone();
            let updates_token = token.clone();
            let repositories_token = token;
            let list = Task::future(async move {
                Message::PackageApkLoaded(epoch, client::apk_list(list_token).await)
            });
            let repositories = Task::future(async move {
                Message::PackageApkRepositoriesLoaded(
                    epoch,
                    client::apk_repositories(repositories_token).await,
                )
            });
            let mut tasks = vec![list, repositories];
            if auto.apk {
                self.packages.updates_checking = true;
                tasks.push(Task::future(async move {
                    // The automatic check lists against the cached index:
                    // an app start must not write the index cache (or
                    // need the network); the button refreshes.
                    Message::PackageApkUpdatesLoaded(
                        epoch,
                        seq,
                        client::apk_updates(updates_token, false).await,
                    )
                }));
            }
            Task::batch(tasks)
        } else {
            let remotes_token = token.clone();
            let updates_token = token.clone();
            let list = Task::future(async move {
                Message::PackageFlatpakLoaded(epoch, client::flatpak_list(token, system).await)
            });
            let remotes = Task::future(async move {
                Message::PackageFlatpakRemotesLoaded(
                    epoch,
                    client::flatpak_remotes(remotes_token, Some(system)).await,
                )
            });
            let mut tasks = vec![list, remotes];
            if auto.flatpak {
                self.packages.updates_checking = true;
                tasks.push(Task::future(async move {
                    Message::PackageFlatpakUpdatesLoaded(
                        epoch,
                        seq,
                        client::flatpak_updates(updates_token, system).await,
                    )
                }));
            }
            Task::batch(tasks)
        }
    }

    fn finish_apk(
        &mut self,
        epoch: u64,
        result: Result<Vec<ApkPackage>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.busy = false;
        match result {
            Ok(packages) => {
                self.packages.apply_apk(packages);
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// One repository mutation (add/remove/unmask) with the shared
    /// busy flag; the reply replaces the list.
    fn apk_repo_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<Vec<ursine_api::ApkRepository>, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.error = None;
        self.packages.message = None;
        Task::future(async move { Message::PackageApkRepoFinished(epoch, label, future.await) })
    }

    fn finish_apk_repo(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<Vec<ursine_api::ApkRepository>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.action_busy = false;
        match result {
            Ok(repositories) => {
                self.packages.apply_apk_repositories(repositories);
                self.packages.message = Some(label.to_string());
                // The add form clears only after the daemon confirmed.
                self.packages.apk_repo_url.clear();
                self.packages.apk_repo_tag.clear();
                self.packages.pending_apk_repo_remove = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
                // The daemon may have saved the file and failed only
                // `apk update`: refresh the list so the GUI matches
                // the file (a retry then sees the real state).
                if let Some(session) = &self.session {
                    let token = session.token.clone();
                    let epoch = self.epoch;
                    return Task::future(async move {
                        Message::PackageApkRepositoriesLoaded(
                            epoch,
                            client::apk_repositories(token).await,
                        )
                    });
                }
            }
        }
        Task::none()
    }

    fn finish_apk_repositories(
        &mut self,
        epoch: u64,
        result: Result<Vec<ursine_api::ApkRepository>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(repositories) => self.packages.apply_apk_repositories(repositories),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_apk_updates(
        &mut self,
        epoch: u64,
        seq: u64,
        result: Result<client::ApkUpdateCheck, ApiError>,
    ) -> Task<Message> {
        // Wrong generation (tab/scope switch or reload mid-flight): drop.
        if epoch != self.epoch || seq != self.packages.updates_seq {
            return Task::none();
        }
        self.packages.updates_checking = false;
        match result {
            Ok(check) => {
                self.packages.apply_apk_updates(check);
                self.packages.updates_checked = true;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.updates_checked = false;
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// One remote mutation (add/remove) with the shared busy flag; the
    /// reply replaces the remotes list.
    fn flatpak_remote_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<Vec<ursine_api::FlatpakRemote>, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.error = None;
        self.packages.message = None;
        Task::future(async move { Message::FlatpakRemoteFinished(epoch, label, future.await) })
    }

    fn finish_flatpak_remote(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<Vec<ursine_api::FlatpakRemote>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.action_busy = false;
        match result {
            Ok(remotes) => {
                self.packages.apply_flatpak_remotes(remotes);
                self.packages.message = Some(label.to_string());
                self.packages.flatpak_remote_name.clear();
                self.packages.flatpak_remote_url.clear();
                self.packages.pending_flatpak_remote_remove = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_flatpak_remotes(
        &mut self,
        epoch: u64,
        result: Result<Vec<ursine_api::FlatpakRemote>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(remotes) => self.packages.apply_flatpak_remotes(remotes),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_flatpak(
        &mut self,
        epoch: u64,
        result: Result<Vec<FlatpakPackage>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.busy = false;
        match result {
            Ok(packages) => self.packages.apply_flatpak(packages),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_flatpak_updates(
        &mut self,
        epoch: u64,
        seq: u64,
        result: Result<Vec<FlatpakPackage>, ApiError>,
    ) -> Task<Message> {
        // Wrong generation (tab/scope switch or reload mid-flight): drop.
        if epoch != self.epoch || seq != self.packages.updates_seq {
            return Task::none();
        }
        self.packages.updates_checking = false;
        match result {
            Ok(updates) => {
                self.packages.apply_flatpak_updates(updates);
                self.packages.updates_checked = true;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                // The update list is informational: keep the panel usable.
                self.packages.updates_checked = false;
                self.packages.flatpak_updates.clear();
            }
        }
        Task::none()
    }

    fn finish_apk_search(
        &mut self,
        epoch: u64,
        result: Result<Vec<ApkPackage>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.busy = false;
        self.packages.search_busy = false;
        self.packages.installed_page = 0;
        match result {
            Ok(packages) => {
                self.packages.search_apk = packages;
                self.packages.search_open = true;
                self.packages.search_page = 0;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_flatpak_search(
        &mut self,
        epoch: u64,
        result: Result<Vec<FlatpakPackage>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.busy = false;
        self.packages.search_busy = false;
        self.packages.installed_page = 0;
        match result {
            Ok(packages) => {
                self.packages.search_flatpak = packages;
                self.packages.search_open = true;
                self.packages.search_page = 0;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn search_packages(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.busy || self.packages.action_busy {
            return Task::none();
        }
        let query = self.packages.query.trim().to_string();
        if query.is_empty() {
            self.packages.error = Some("Enter a search term.".into());
            return Task::none();
        }
        let kind = self.packages.kind.unwrap_or(PackageKind::Apk);
        let system = self.packages.system;
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.busy = true;
        self.packages.search_busy = true;
        self.packages.search_open = true;
        self.packages.search_page = 0;
        self.packages.error = None;
        Task::future(async move {
            match kind {
                PackageKind::Apk => {
                    Message::PackageApkSearchLoaded(epoch, client::apk_search(token, query).await)
                }
                PackageKind::Flatpak => Message::PackageFlatpakSearchLoaded(
                    epoch,
                    client::flatpak_search(token, query, system).await,
                ),
            }
        })
    }

    fn install_package_input(&mut self) -> Task<Message> {
        let input = self.packages.install.trim().to_string();
        if input.is_empty() {
            self.packages.error = Some("Enter a package name.".into());
            return Task::none();
        }
        self.install_package(input)
    }

    fn install_package(&mut self, package: String) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let kind = self.packages.kind.unwrap_or(PackageKind::Apk);
        if kind == PackageKind::Flatpak {
            // Flatpak installs confirm first with remote sizes.
            return self.start_flatpak_install_confirm(package);
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        self.packages.pending_remove = None;
        Task::future(async move {
            let result = client::apk_install(token, package).await;
            Message::PackageActionFinished(epoch, "install".into(), result)
        })
    }

    /// Fetch `flatpak remote-info` for the pending install so the confirm
    /// step can show version and sizes. A failed lookup still opens the
    /// confirm (the install job reports its own errors).
    fn start_flatpak_install_confirm(&mut self, app_id: String) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let system = self.packages.system;
        let remote = self.packages.selected_remote();
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        self.packages.pending_install = None;
        Task::future(async move {
            let result = client::flatpak_info(token, app_id.clone(), remote, system).await;
            Message::PackageInstallInfoLoaded(epoch, app_id, result)
        })
    }

    fn finish_flatpak_install_info(
        &mut self,
        epoch: u64,
        app_id: String,
        result: Result<FlatpakInfo, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.packages.action_busy = false;
        let (info, info_error) = match result {
            Ok(info) => (Some(info), None),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                (None, Some(friendly(&error)))
            }
        };
        self.packages.pending_install = Some(crate::packages::PendingInstall {
            app_id,
            info,
            info_error,
        });
        Task::none()
    }

    fn confirm_flatpak_install(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let Some(pending) = self.packages.pending_install.take() else {
            return Task::none();
        };
        let system = self.packages.system;
        let remote = self.packages.selected_remote();
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            let result = client::flatpak_install(token, pending.app_id, system, remote).await;
            Message::PackageActionFinished(epoch, "install".into(), result)
        })
    }

    fn preview_apk_package(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let package = self.packages.install.trim().to_string();
        if package.is_empty() || self.packages.action_busy {
            return Task::none();
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            Message::PackagePreviewFinished(epoch, client::apk_preview(token, package).await)
        })
    }

    /// apk-style preview for flatpak: fetch the ref info and show it
    /// as the top message (the install confirm stays a separate step).
    fn preview_flatpak_package(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let app_id = self.packages.install.trim().to_string();
        if app_id.is_empty() || self.packages.action_busy {
            return Task::none();
        }
        let system = self.packages.system;
        let remote = self.packages.selected_remote();
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            let result = client::flatpak_info(token, app_id, remote, system).await;
            Message::FlatpakPreviewFinished(epoch, result)
        })
    }

    fn upgrade_apk_package(&mut self, package: String) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            Message::PackageActionFinished(
                epoch,
                "upgrade package".into(),
                client::apk_upgrade_package(token, package).await,
            )
        })
    }

    fn upgrade_flatpak_package(&mut self, app_id: String) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let system = self.packages.system;
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            Message::PackageActionFinished(
                epoch,
                "upgrade package".into(),
                client::flatpak_update_app(token, app_id, system).await,
            )
        })
    }

    fn confirm_package_update(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(kind) = self.packages.pending_update.take() else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let system = self.packages.system;
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            let result = match kind {
                PackageKind::Apk => client::apk_upgrade(token).await,
                PackageKind::Flatpak => client::flatpak_update(token, system).await,
            };
            Message::PackageActionFinished(epoch, "update".into(), result)
        })
    }

    fn confirm_package_remove(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some((kind, _name, id)) = self.packages.pending_remove.take() else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let system = self.packages.system;
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            let result = match kind {
                PackageKind::Apk => client::apk_remove(token, id).await,
                PackageKind::Flatpak => client::flatpak_remove(token, id, system).await,
            };
            Message::PackageActionFinished(epoch, "remove".into(), result)
        })
    }

    fn confirm_flatpak_orphans(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.packages.action_busy || self.job.is_some() {
            return Task::none();
        }
        let system = self.packages.system;
        let token = session.token.clone();
        let epoch = self.epoch;
        self.packages.action_busy = true;
        self.packages.message = None;
        self.packages.error = None;
        Task::future(async move {
            let result = client::flatpak_remove_orphans(token, system).await;
            Message::PackageActionFinished(epoch, "orphans".into(), result)
        })
    }

    /// One-line completion summary shown in the panel and the box header.
    fn job_summary(job: &JobView) -> String {
        let outcome = match (job.status, job.exit_code) {
            (JobStatus::Running, _) => "running".to_string(),
            (JobStatus::Done, Some(0)) => "completed".into(),
            (JobStatus::Done, Some(code)) => format!("failed (exit {code})"),
            (JobStatus::Done, None) => "failed".into(),
        };
        if job.truncated {
            format!("{} — {outcome} (output truncated)", job.label)
        } else {
            format!("{} — {outcome}", job.label)
        }
    }

    /// Start polling a background job. The owning panel's busy flag stays
    /// set until the job reports `done`, so no second mutation can start.
    /// One job is tracked at a time: never hijack a running poll chain.
    fn track_job(
        &mut self,
        origin: JobOrigin,
        job_id: String,
        label: String,
        reload: bool,
    ) -> Task<Message> {
        if self.job.is_some() {
            self.release_job(
                origin,
                "Wait for the running package operation to finish.".into(),
            );
            return Task::none();
        }
        self.job = Some(JobView {
            id: job_id,
            label,
            origin,
            reload,
            offset: 0,
            buffer: String::new(),
            status: JobStatus::Running,
            exit_code: None,
            failure: None,
            truncated: false,
            detached: false,
        });
        self.poll_job()
    }

    /// Chain one `job_output` poll; completion stops the chain by itself.
    fn poll_job(&self) -> Task<Message> {
        let Some(job) = &self.job else {
            return Task::none();
        };
        if job.status == JobStatus::Done || job.detached {
            return Task::none();
        }
        let token = self.token();
        let epoch = self.epoch;
        let job_id = job.id.clone();
        let offset = job.offset;
        Task::future(async move {
            // Small delay: chained polls must not flood the socket.
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            let result = client::job_output(token, job_id.clone(), offset).await;
            Message::JobPolled(epoch, job_id, result)
        })
    }

    /// Snap the job output box to the bottom so appended lines stay visible.
    fn snap_job_bottom() -> Task<Message> {
        iced::widget::operation::snap_to(
            iced::widget::Id::new(JOB_SCROLL_ID),
            scrollable::RelativeOffset {
                x: None,
                y: Some(1.0),
            },
        )
    }

    /// Release a panel's busy flag and record the job outcome in its message.
    fn release_job(&mut self, origin: JobOrigin, message: String) {
        match origin {
            JobOrigin::Packages => {
                self.packages.action_busy = false;
                self.packages.message = Some(message);
            }
            JobOrigin::Aide => {
                self.aide.action_busy = false;
                self.aide.message = Some(message);
            }
            JobOrigin::Store => {
                self.store.action_busy = false;
                self.store.action_label = None;
                self.store.action_started = None;
                self.store.action_message = Some(message);
            }
            JobOrigin::Lynis => {
                self.lynis.action_busy = false;
                self.lynis.message = Some(message);
            }
        }
    }

    fn job_polled(
        &mut self,
        epoch: u64,
        job_id: &str,
        result: Result<JobOutput, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            self.job = None;
            return Task::none();
        }
        // Drop a poll that belongs to a job this panel no longer tracks.
        if self.job.as_ref().is_none_or(|job| job.id != job_id) {
            return Task::none();
        }
        let out = match result {
            Ok(out) => out,
            Err(error) => {
                if self.handle_session_error(&error) {
                    self.job = None;
                    return Task::none();
                }
                // Poll failed (daemon restart, socket error): freeze the box
                // with everything captured so far and stop the chain.
                if let Some(job) = self.job.as_mut() {
                    job.detached = true;
                    let origin = job.origin;
                    self.release_job(origin, friendly(&error));
                }
                return Task::none();
            }
        };
        let prev_offset = self.job.as_ref().map_or(0, |job| job.offset);
        let appended = !out.lines.is_empty();
        let advanced = out.offset.saturating_sub(prev_offset);
        let status = {
            let Some(job) = self.job.as_mut() else {
                return Task::none();
            };
            job.buffer.push_str(&out.lines);
            job.offset = out.offset;
            job.status = out.status;
            job.exit_code = out.exit_code;
            job.failure = out.failure;
            job.truncated = out.truncated;
            job.status
        };
        // Keep pulling while running, and after `done` while the last poll
        // filled a whole page — the tail beyond 64 KiB would be lost.
        let more_pages = advanced >= JOB_POLL_PAGE_BYTES - 4;
        if status != JobStatus::Done || more_pages {
            let mut chain = self.poll_job();
            if appended {
                chain = Task::batch([chain, Self::snap_job_bottom()]);
            }
            return chain;
        }
        let Some(job) = self.job.as_ref() else {
            return Task::none();
        };
        let origin = job.origin;
        let reload = job.reload;
        let summary = Self::job_summary(job);
        self.release_job(origin, summary);
        let chain = if reload {
            match origin {
                JobOrigin::Packages => {
                    self.load_packages(self.packages.kind.unwrap_or(PackageKind::Apk))
                }
                JobOrigin::Aide => self.load_aide(),
                JobOrigin::Store => self.load_store(),
                JobOrigin::Lynis => self.load_lynis(),
            }
        } else {
            Task::none()
        };
        if appended {
            return Task::batch([chain, Self::snap_job_bottom()]);
        }
        chain
    }

    fn finish_package_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(value) => {
                self.packages.error = None;
                if let Some(job_id) = value
                    .get("job_id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
                {
                    // Busy stays on until the tracked job reports done.
                    self.packages.message = Some(format!("{label}: started"));
                    return self.track_job(JobOrigin::Packages, job_id, label.to_string(), true);
                }
                self.packages.action_busy = false;
                let detail = value
                    .get("output")
                    .and_then(|value| value.as_str())
                    .unwrap_or(label);
                self.packages.message = Some(detail.lines().next().unwrap_or(label).to_string());
                return self.load_packages(self.packages.kind.unwrap_or(PackageKind::Apk));
            }
            Err(error) => {
                self.packages.action_busy = false;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn nav_entries(&self) -> Vec<NavEntry> {
        let entries: [(Screen, &'static str, &'static [u8]); 23] = [
            (Screen::Home, "Overview", ICON_OVERVIEW),
            (Screen::Packages, "Package manager", ICON_PACKAGES),
            (Screen::Printers, "Printers", ICON_PRINTERS),
            (Screen::Scanners, "Scanners", ICON_SCANNERS),
            (Screen::Firewall, "Firewall", ICON_FIREWALL),
            (Screen::Services, "Services", ICON_SERVICES),
            (Screen::Disks, "Disks", ICON_DISKS),
            (Screen::Bluetooth, "Bluetooth", ICON_BLUETOOTH),
            (Screen::Network, "Network", ICON_NETWORK),
            (Screen::Snapshots, "Snapshots", ICON_SNAPSHOTS),
            (Screen::Users, "Users", ICON_USERS),
            (Screen::Niri, "Niri desktop", ICON_NIRI),
            (Screen::Theming, "Theming", ICON_THEMING),
            (Screen::Logs, "Logs", ICON_LOGS),
            (Screen::Crontab, "Crontab", ICON_CRONTAB),
            (Screen::Booster, "Booster", ICON_BOOSTER),
            (Screen::Apparmor, "AppArmor", ICON_APPARMOR),
            (Screen::Tracee, "Runtime detection", ICON_TRACEE),
            (Screen::Auditd, "System audit", ICON_AUDITD),
            (Screen::Fail2ban, "Login protection", ICON_FAIL2BAN),
            (Screen::Aide, "File integrity", ICON_AIDE),
            (Screen::Lynis, "Security report", ICON_LYNIS),
            (Screen::Settings, "Settings", ICON_SETTINGS),
        ];
        entries
            .into_iter()
            .filter(|(screen, _, _)| !self.screen_hidden(*screen))
            .map(|(screen, label, icon)| {
                (
                    label,
                    icon,
                    screen,
                    self.screen == screen,
                    self.screen_available(screen),
                    Self::navigate(screen),
                )
            })
            .collect()
    }

    fn themed_icon(icon: &'static [u8], selected: bool, size: f32) -> Element<'static, Message> {
        svg(svg::Handle::from_memory(icon))
            .width(size)
            .height(size)
            .style(move |palette: &Theme, _| svg::Style {
                color: Some(if selected {
                    palette.palette().primary
                } else {
                    theme::muted_text_color(palette)
                }),
            })
            .into()
    }

    fn nav_item(
        label: &'static str,
        icon: &'static [u8],
        selected: bool,
        available: bool,
        message: Message,
    ) -> Element<'static, Message> {
        iced_button(
            row![
                Self::themed_icon(icon, selected, 16.0),
                text(label).size(14)
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .style(move |palette, status| theme::nav_button(palette, status, selected))
        .width(Fill)
        .padding([8, 12])
        .on_press_maybe((available && !selected).then_some(message))
        .into()
    }

    fn rail_nav_item(
        label: &'static str,
        icon: &'static [u8],
        selected: bool,
        available: bool,
        message: Message,
    ) -> Element<'static, Message> {
        let button = iced_button(
            container(Self::themed_icon(icon, selected, 18.0))
                .width(Fill)
                .height(Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .style(move |palette, status| theme::nav_button(palette, status, selected))
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(40.0))
        .padding(0)
        .on_press_maybe((available && !selected).then_some(message));
        tooltip::Tooltip::new(button, text(label).size(12), tooltip::Position::Right)
            .gap(4)
            .padding(4)
            .delay(std::time::Duration::from_millis(300))
            .style(container::rounded_box)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let header = column![
            text("Ursine").size(20).font(theme::HEADING_FONT),
            text("FeralOS control center")
                .size(12)
                .style(theme::muted_text_style),
        ]
        .spacing(2);
        let mut nav: Vec<Element<'_, Message>> = Vec::new();
        for (label, icon, _screen, selected, available, message) in self.nav_entries() {
            nav.push(Self::nav_item(label, icon, selected, available, message));
        }
        let footer = column![
            text(format!("Signed in as {}", self.home.user))
                .size(12)
                .style(theme::muted_text_style),
            text(format!("Ursine v{}", env!("CARGO_PKG_VERSION")))
                .size(12)
                .style(theme::muted_text_style),
            iced_button(
                row![
                    Self::themed_icon(ICON_SIGNOUT, false, 16.0),
                    text("Sign out").size(14)
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .style(theme::sidebar_button)
            .width(Fill)
            .padding([8, 12])
            .on_press(Message::SignOut),
        ]
        .spacing(6);
        let items = column![
            header,
            container(iced::widget::space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            scrollable(column(nav).spacing(4).width(Fill))
                .height(Fill)
                .width(Fill),
            container(iced::widget::space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            footer,
        ]
        .spacing(10);
        container(items)
            .width(Length::Fixed(ui::SIDEBAR_WIDTH))
            .height(Fill)
            .padding([14, 10])
            .style(theme::sidebar_panel)
            .into()
    }

    fn view_rail(&self) -> Element<'_, Message> {
        let brand = tooltip::Tooltip::new(
            container(
                svg(svg::Handle::from_memory(ICON_BRAND))
                    .width(22)
                    .height(22)
                    .style(|palette: &Theme, _| svg::Style {
                        color: Some(palette.palette().primary),
                    }),
            )
            .width(Fill)
            .align_x(Alignment::Center),
            text("Ursine").size(12),
            tooltip::Position::Right,
        )
        .gap(4)
        .padding(4)
        .delay(std::time::Duration::from_millis(300))
        .style(container::rounded_box);
        let mut nav: Vec<Element<'_, Message>> = Vec::new();
        for (label, icon, _screen, selected, available, message) in self.nav_entries() {
            nav.push(Self::rail_nav_item(
                label, icon, selected, available, message,
            ));
        }
        let sign_out = tooltip::Tooltip::new(
            iced_button(
                container(Self::themed_icon(ICON_SIGNOUT, false, 18.0))
                    .width(Fill)
                    .height(Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            )
            .style(theme::sidebar_button)
            .width(Length::Fixed(44.0))
            .height(Length::Fixed(40.0))
            .padding(0)
            .on_press(Message::SignOut),
            text("Sign out").size(12),
            tooltip::Position::Right,
        )
        .gap(4)
        .padding(4)
        .delay(std::time::Duration::from_millis(300))
        .style(container::rounded_box);
        let items = column![
            brand,
            container(iced::widget::space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            scrollable(column(nav).spacing(6).width(Fill))
                .height(Fill)
                .width(Fill),
            container(iced::widget::space())
                .height(1)
                .width(Fill)
                .style(theme::divider),
            container(sign_out).width(Fill).align_x(Alignment::Center),
        ]
        .spacing(8);
        container(items)
            .width(Length::Fixed(ui::NAV_RAIL_WIDTH))
            .height(Fill)
            .padding([10, 8])
            .style(theme::sidebar_panel)
            .into()
    }

    fn navigate(screen: Screen) -> Message {
        match screen {
            Screen::Home => Message::BackHome,
            Screen::Settings => Message::OpenSettings,
            Screen::Packages => Message::OpenPackageManager,
            Screen::Snapshots => Message::OpenSnapshots,
            Screen::Users => Message::OpenUsers,
            Screen::Niri => Message::OpenNiri,
            Screen::Printers => Message::OpenPrinters,
            Screen::Scanners => Message::OpenScanners,
            Screen::Firewall => Message::OpenFirewall,
            Screen::Services => Message::OpenServices,
            Screen::Disks => Message::OpenDisks,
            Screen::Bluetooth => Message::OpenBluetooth,
            Screen::Network => Message::OpenNetwork,
            Screen::Theming => Message::OpenTheming,
            Screen::Logs => Message::OpenLogs,
            Screen::Crontab => Message::OpenCrontab,
            Screen::Booster => Message::OpenBooster,
            Screen::Apparmor => Message::OpenApparmor,
            Screen::Tracee => Message::OpenTracee,
            Screen::Auditd => Message::OpenAuditd,
            Screen::Fail2ban => Message::OpenFail2ban,
            Screen::Aide => Message::OpenAide,
            Screen::Lynis => Message::OpenLynis,
        }
    }

    /// Load the Login protection view: server state and the saved settings.
    fn load_fail2ban(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.fail2ban.busy || self.fail2ban.action_busy {
            return Task::none();
        }
        self.fail2ban.busy = true;
        self.fail2ban.error = None;
        self.fail2ban.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::Fail2banLoaded(epoch, fail2ban_snapshot(token).await) })
    }

    fn finish_fail2ban_loaded(
        &mut self,
        epoch: u64,
        result: Result<(ursine_api::Fail2banStatus, ursine_api::Fail2banSettings), ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch || self.fail2ban.action_busy {
            return Task::none();
        }
        self.fail2ban.busy = false;
        match result {
            Ok((status, settings)) => self.fail2ban.apply_loaded(status, &settings),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.fail2ban.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Run the confirmed change; the pending one is taken only when it can run.
    fn run_fail2ban_op(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.fail2ban.action_busy || self.fail2ban.busy {
            return Task::none();
        }
        let Some(op) = self.fail2ban.pending.take() else {
            return Task::none();
        };
        self.fail2ban.action_busy = true;
        self.fail2ban.error = None;
        self.fail2ban.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = match op {
                Fail2banOp::Ban { jail, ip } => client::fail2ban_ban(token, jail, ip)
                    .await
                    .map(|change| format!("Banned {} in jail {}.", change.ip, change.jail)),
                Fail2banOp::Unban { jail, ip } => client::fail2ban_unban(token, jail, ip)
                    .await
                    .map(|change| {
                        format!("Lifted the ban on {} in jail {}.", change.ip, change.jail)
                    }),
                Fail2banOp::Save(patch) => client::fail2ban_set_settings(token, patch)
                    .await
                    .map(|written| {
                        if written.reloaded {
                            "Settings saved and reloaded.".to_string()
                        } else {
                            "Settings saved. The server is stopped, so the values apply at its next start."
                                .to_string()
                        }
                    }),
            };
            Message::Fail2banOpDone(epoch, result)
        })
    }

    fn finish_fail2ban_op(
        &mut self,
        epoch: u64,
        result: Result<String, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.fail2ban.action_busy = false;
        match result {
            Ok(text) => {
                // Reload what the server and the file now say; the reload
                // clears the message, so the result text is set after it.
                let reload = self.load_fail2ban();
                self.fail2ban.message = Some(text);
                return reload;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.fail2ban.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn cap_available(&self, capability: Capability) -> bool {
        self.home
            .caps
            .iter()
            .find(|report| report.capability == capability)
            .is_some_and(|report| report.available)
    }

    /// Module switches from the last config snapshot (`None` = not loaded).
    fn module_off(&self, module: ModuleId) -> bool {
        let Some(config) = self.settings.config.as_ref() else {
            return false;
        };
        crate::home::module_mode(&config.modules, module) == TriState::Off
    }

    /// Sidebar visibility: a module switched off in Settings, or one whose
    /// capability is missing, leaves the rail. The Home screen still lists
    /// every module with its install hint.
    fn screen_hidden(&self, screen: Screen) -> bool {
        if !self.screen_available(screen) {
            return true;
        }
        match screen {
            Screen::Home | Screen::Settings => false,
            Screen::Packages => {
                self.module_off(ModuleId::PackagesNix)
                    && self.module_off(ModuleId::PackagesApk)
                    && self.module_off(ModuleId::PackagesFlatpak)
            }
            Screen::Printers => self.module_off(ModuleId::Printers),
            Screen::Scanners => self.module_off(ModuleId::Scanners),
            Screen::Firewall => self.module_off(ModuleId::Firewall),
            Screen::Services => self.module_off(ModuleId::Services),
            Screen::Disks => self.module_off(ModuleId::Disks),
            Screen::Bluetooth => self.module_off(ModuleId::Bluetooth),
            Screen::Network => self.module_off(ModuleId::Network),
            Screen::Snapshots => self.module_off(ModuleId::Snapshots),
            Screen::Users => self.module_off(ModuleId::Users),
            Screen::Niri => self.module_off(ModuleId::Niri),
            Screen::Theming => self.module_off(ModuleId::Theming),
            Screen::Logs => self.module_off(ModuleId::Logs),
            Screen::Crontab => self.module_off(ModuleId::Crontab),
            Screen::Booster => self.module_off(ModuleId::Booster),
            Screen::Apparmor => self.module_off(ModuleId::Apparmor),
            Screen::Tracee => self.module_off(ModuleId::Tracee),
            Screen::Auditd => self.module_off(ModuleId::Auditd),
            Screen::Fail2ban => self.module_off(ModuleId::Fail2ban),
            Screen::Aide => self.module_off(ModuleId::Aide),
            Screen::Lynis => self.module_off(ModuleId::Lynis),
        }
    }

    fn screen_available(&self, screen: Screen) -> bool {
        match screen {
            Screen::Home | Screen::Settings | Screen::Logs => true,
            Screen::Crontab => self.cap_available(Capability::Crontab),
            Screen::Booster => self.cap_available(Capability::Booster),
            Screen::Apparmor => self.cap_available(Capability::Apparmor),
            Screen::Tracee => self.cap_available(Capability::Tracee),
            Screen::Auditd => self.cap_available(Capability::Auditd),
            Screen::Fail2ban => self.cap_available(Capability::Fail2ban),
            Screen::Aide => self.cap_available(Capability::Aide),
            Screen::Lynis => self.cap_available(Capability::Lynis),
            Screen::Packages => {
                self.cap_available(Capability::Nix)
                    || self.cap_available(Capability::Apk)
                    || self.cap_available(Capability::Flatpak)
            }
            Screen::Snapshots => {
                self.cap_available(Capability::Btrbk) && self.cap_available(Capability::Btrfs)
            }
            Screen::Users => self.cap_available(Capability::Shadow),
            Screen::Niri => self.cap_available(Capability::Niri),
            Screen::Printers => self.cap_available(Capability::Cups),
            Screen::Scanners => self.cap_available(Capability::Sane),
            Screen::Firewall => self.cap_available(Capability::Firewalld),
            Screen::Services => {
                self.cap_available(Capability::OpenRc) || self.cap_available(Capability::Dinit)
            }
            Screen::Disks => self.cap_available(Capability::Parted),
            Screen::Bluetooth => self.cap_available(Capability::Bluez),
            Screen::Network => self.cap_available(Capability::NetworkManager),
            Screen::Theming => self.cap_available(Capability::Theming),
        }
    }

    fn token(&self) -> SessionToken {
        self.session
            .as_ref()
            .map_or_else(|| SessionToken::new(""), |session| session.token.clone())
    }

    /// Manual/entry load: shows the busy indicator and does not pile up.
    fn load_printers(&mut self) -> Task<Message> {
        self.load_printers_inner(true)
    }

    /// Tick/action reload: no busy indicator (avoids a 3 s flicker) and
    /// allowed to overlap an in-flight read so a finished mutation is
    /// never dropped behind a live tick (the newer reply wins).
    fn load_printers_silent(&mut self) -> Task<Message> {
        self.load_printers_inner(false)
    }

    fn load_printers_inner(&mut self, visible: bool) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.printers.action_busy {
            return Task::none();
        }
        if visible && self.printers.busy {
            return Task::none();
        }
        if visible {
            self.printers.busy = true;
            // Deliberately no `error = None` here: a persistent daemon
            // error (or form validation message) must not blink off on
            // every poll; `apply` clears it on the next success.
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::PrintersLoaded(epoch, client::printer_page(token).await) },
        )
    }

    fn finish_printers(
        &mut self,
        epoch: u64,
        result: Result<(Vec<ursine_api::Printer>, Vec<ursine_api::PrintJob>), ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.printers.busy = false;
        match result {
            Ok((printers, jobs)) => self.printers.apply(printers, jobs),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.printers.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn add_printer(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.printers.action_busy {
            return Task::none();
        }
        let name = self.printers.name.trim().to_string();
        let uri = self.printers.uri.trim().to_string();
        if name.is_empty() || uri.is_empty() {
            self.printers.error = Some("Name and URI are required.".into());
            return Task::none();
        }
        let description = self.printers.description.trim().to_string();
        let location = self.printers.location.trim().to_string();
        let token = session.token.clone();
        let epoch = self.epoch;
        self.printers.action_busy = true;
        self.printers.error = None;
        Task::future(async move {
            let result = client::add_printer(token, name, uri, description, location).await;
            Message::PrinterActionFinished(epoch, "add".into(), result)
        })
    }

    fn add_printer_manual(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.printers.action_busy {
            return Task::none();
        }
        let name = self.printers.name.trim().to_string();
        let uri = self.printers.uri.trim().to_string();
        if name.is_empty() || uri.is_empty() {
            self.printers.error = Some("Name and URI are required.".into());
            return Task::none();
        }
        let description = self.printers.description.trim().to_string();
        let location = self.printers.location.trim().to_string();
        let driver = self.printers.manual_driver.trim().to_string();
        let ppd = self.printers.manual_ppd.trim().to_string();
        let options = self
            .printers
            .manual_options
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        let token = session.token.clone();
        let epoch = self.epoch;
        self.printers.action_busy = true;
        self.printers.error = None;
        Task::future(async move {
            let result = client::add_printer_manual(
                token,
                name,
                uri,
                driver,
                ppd,
                description,
                location,
                options,
            )
            .await;
            Message::PrinterActionFinished(epoch, "add_manual".into(), result)
        })
    }

    fn set_printer_options(&mut self) -> Task<Message> {
        let name = self.printers.options_name.trim().to_string();
        let options: Vec<String> = self
            .printers
            .options_text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        if name.is_empty() || options.is_empty() {
            self.printers.error = Some("Printer name and at least one option are required.".into());
            return Task::none();
        }
        let token = self.token();
        self.printer_action(
            "set printer options",
            client::set_printer_options(token, name, options),
        )
    }

    fn printer_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<serde_json::Value, ApiError>> + Send + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.printers.action_busy {
            return Task::none();
        }
        let epoch = self.epoch;
        let label = label.to_string();
        self.printers.action_busy = true;
        self.printers.error = None;
        Task::future(async move { Message::PrinterActionFinished(epoch, label, future.await) })
    }

    fn finish_printer_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.printers.action_busy = false;
        match result {
            Ok(_) => {
                self.printers.message = Some(label.to_string());
                self.printers.error = None;
                return self.load_printers_silent();
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.printers.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_scanners(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.scanners.busy || self.scanners.action_busy {
            return Task::none();
        }
        self.scanners.busy = true;
        self.scanners.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::ScannersLoaded(epoch, client::scanner_config(token).await) },
        )
    }

    fn finish_scanners(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::ScannerConfigView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.scanners.busy = false;
        match result {
            Ok(view) => self.scanners.apply(view),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.scanners.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn save_scanner(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.scanners.action_busy {
            return Task::none();
        }
        let name = self.scanners.name.trim().to_string();
        let address = self.scanners.address.trim().to_string();
        if name.is_empty() || address.is_empty() {
            self.scanners.error = Some("Name and address are required.".into());
            return Task::none();
        }
        let protocol = ["WSD", "eSCL"]
            .get(self.scanners.protocol)
            .copied()
            .unwrap_or("WSD")
            .to_string();
        let token = session.token.clone();
        let epoch = self.epoch;
        self.scanners.action_busy = true;
        self.scanners.error = None;
        Task::future(async move {
            let result = client::set_scanner_device(token, name, address, protocol).await;
            Message::ScannerActionFinished(epoch, "saved".into(), result)
        })
    }

    fn remove_scanner(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(name) = self.scanners.pending_remove.take() else {
            return Task::none();
        };
        if self.scanners.action_busy {
            return Task::none();
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        self.scanners.action_busy = true;
        self.scanners.error = None;
        Task::future(async move {
            let result = client::remove_scanner_device(token, name).await;
            Message::ScannerActionFinished(epoch, "removed".into(), result)
        })
    }

    fn set_scanner_discovery(&mut self, enabled: bool) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.scanners.action_busy {
            return Task::none();
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        self.scanners.action_busy = true;
        self.scanners.error = None;
        Task::future(async move {
            let result = client::set_scanner_discovery(token, enabled).await;
            Message::ScannerActionFinished(epoch, "discovery".into(), result)
        })
    }

    fn finish_scanner_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<ursine_api::ScannerConfigView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.scanners.action_busy = false;
        match result {
            Ok(view) => {
                self.scanners.apply(view);
                self.scanners.message = Some(label.to_string());
                self.scanners.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.scanners.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_firewall(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.firewall.busy || self.firewall.action_busy {
            return Task::none();
        }
        self.firewall.busy = true;
        self.firewall.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::FirewallLoaded(epoch, client::firewall_status(token).await) },
        )
    }

    fn finish_firewall(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::FirewallStatus, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.firewall.busy = false;
        match result {
            Ok(status) => self.firewall.apply(status),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.firewall.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn firewall_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<ursine_api::FirewallStatus, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.firewall.action_busy {
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.firewall.action_busy = true;
        self.firewall.error = None;
        Task::future(async move { Message::FirewallActionFinished(epoch, label, future.await) })
    }

    fn finish_firewall_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<ursine_api::FirewallStatus, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.firewall.action_busy = false;
        match result {
            Ok(status) => {
                self.firewall.apply(status);
                self.firewall.message = Some(label.to_string());
                self.firewall.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.firewall.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_services(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.services.busy || self.services.action_busy {
            return Task::none();
        }
        self.services.busy = true;
        self.services.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::ServicesLoaded(epoch, client::service_list(token).await) },
        )
    }

    fn finish_services(
        &mut self,
        epoch: u64,
        result: Result<Vec<ursine_api::Service>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.services.busy = false;
        match result {
            Ok(services) => self.services.apply(services),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.services.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn confirm_service(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some((name, op)) = self.services.pending.take() else {
            return Task::none();
        };
        if self.services.action_busy {
            return Task::none();
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        self.services.action_busy = true;
        self.services.error = None;
        Task::future(async move {
            let result = client::service_action(token, name, op).await;
            Message::ServiceActionFinished(epoch, "service".into(), result)
        })
    }

    fn finish_service_action(
        &mut self,
        epoch: u64,
        _name: &str,
        result: Result<Vec<ursine_api::Service>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.services.action_busy = false;
        match result {
            Ok(services) => {
                self.services.apply(services);
                self.services.message = Some("Service updated.".into());
                self.services.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.services.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_disks(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.disks.busy || self.disks.action_busy {
            return Task::none();
        }
        self.disks.busy = true;
        self.disks.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::DisksLoaded(epoch, client::disk_list(token).await) })
    }

    /// Run one destructive disk flow (format/partition) with the shared
    /// busy flag; the reply refreshes the list and closes the form.
    fn disk_flow(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<ursine_api::DiskView, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.disks.action_busy || self.job.is_some() {
            self.disks.error = Some("Another disk operation is running.".into());
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.disks.action_busy = true;
        self.disks.error = None;
        self.disks.message = None;
        Task::future(async move {
            Message::DiskFlowFinished(epoch, future.await.map(|view| (label, view)))
        })
    }

    fn finish_disk_flow(
        &mut self,
        epoch: u64,
        result: Result<(String, ursine_api::DiskView), ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.disks.action_busy = false;
        match result {
            Ok((label, view)) => {
                self.disks.apply(view);
                self.disks.message = Some(label);
                self.disks.cancel_flow();
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                // Keep the form open so the typed confirmation survives.
                self.disks.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_disks(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::DiskView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.disks.busy = false;
        match result {
            Ok(view) => self.disks.apply(view),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.disks.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn disk_action(&mut self, device: String, mount: bool) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.disks.action_busy {
            return Task::none();
        }
        let token = session.token.clone();
        let epoch = self.epoch;
        let label = if mount { "mount" } else { "unmount" }.to_string();
        self.disks.action_busy = true;
        self.disks.error = None;
        Task::future(async move {
            let result = if mount {
                client::disk_mount(token, device).await
            } else {
                client::disk_unmount(token, device).await
            };
            Message::DiskActionFinished(epoch, label, result)
        })
    }

    fn finish_disk_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<ursine_api::DiskView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.disks.action_busy = false;
        match result {
            Ok(view) => {
                self.disks.apply(view);
                self.disks.message = Some(label.to_string());
                self.disks.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.disks.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_bluetooth(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.bluetooth.busy || self.bluetooth.action_busy {
            return Task::none();
        }
        self.bluetooth.busy = true;
        self.bluetooth.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::BluetoothLoaded(epoch, client::bluetooth_view(token).await) },
        )
    }

    fn finish_bluetooth(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::BluetoothView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.bluetooth.busy = false;
        match result {
            Ok(view) => self.bluetooth.apply(view),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.bluetooth.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn bluetooth_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<ursine_api::BluetoothView, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.bluetooth.action_busy {
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.bluetooth.action_busy = true;
        self.bluetooth.error = None;
        Task::future(async move { Message::BluetoothActionFinished(epoch, label, future.await) })
    }

    fn finish_bluetooth_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<ursine_api::BluetoothView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.bluetooth.action_busy = false;
        match result {
            Ok(view) => {
                self.bluetooth.apply(view);
                self.bluetooth.message = Some(label.to_string());
                self.bluetooth.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.bluetooth.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_network(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.network.busy || self.network.action_busy {
            return Task::none();
        }
        self.network.busy = true;
        self.network.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::NetworkLoaded(epoch, client::network_view(token).await) },
        )
    }

    fn finish_network(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::NetworkView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.network.busy = false;
        match result {
            Ok(view) => self.network.apply(view),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.network.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Detect the shell source, then fetch the snapshot when available.
    fn load_theming(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.theming.busy || self.theming.apply_busy {
            return Task::none();
        }
        self.theming.busy = true;
        self.theming.error = None;
        self.theming.message = None;
        self.theming.report = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::ThemingStatusLoaded(epoch, client::theming_status(token).await)
        })
    }

    fn finish_theming_status(
        &mut self,
        epoch: u64,
        result: Result<ThemingStatus, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(status) => {
                self.theming.show_minimize = status.show_minimize;
                self.theming.status = Some(status.clone());
                if !status.available {
                    self.theming.busy = false;
                    return Task::none();
                }
                // Snapshot next: the apply button needs the palette.
                let Some(session) = &self.session else {
                    self.theming.busy = false;
                    return Task::none();
                };
                let token = session.token.clone();
                return Task::future(async move {
                    Message::ThemingSnapshotLoaded(epoch, client::theming_snapshot(token).await)
                });
            }
            Err(error) => {
                self.theming.busy = false;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.theming.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_theming_snapshot(
        &mut self,
        epoch: u64,
        result: Result<ThemeSnapshot, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.theming.busy = false;
        match result {
            Ok(snapshot) => {
                self.theming.snapshot = Some(snapshot);
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.theming.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn apply_theming(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.theming.busy || self.theming.apply_busy || self.theming.snapshot.is_none() {
            return Task::none();
        }
        self.theming.apply_busy = true;
        // Leave the confirmation step behind (stayed visible since 0.21.0).
        self.theming.confirm_apply = false;
        self.theming.error = None;
        self.theming.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        let show_minimize = self.theming.show_minimize;
        Task::future(async move {
            Message::ThemingApplyFinished(epoch, client::theming_apply(token, show_minimize).await)
        })
    }

    fn finish_theming_apply(
        &mut self,
        epoch: u64,
        result: Result<ThemeApplyReport, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.theming.apply_busy = false;
        match result {
            Ok(report) => {
                let failed = report
                    .results
                    .iter()
                    .filter(|r| r.outcome == ursine_api::ApplyOutcome::Failed)
                    .count();
                let written = report
                    .results
                    .iter()
                    .filter(|r| r.outcome == ursine_api::ApplyOutcome::Written)
                    .count();
                self.theming.message = Some(format!(
                    "Applied: {written} written, {failed} failed. Restart apps or the session to see every change."
                ));
                self.theming.report = Some(report);
                return self.refresh_appearance();
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.theming.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Run `wallpaper_set` for the typed path (the daemon validates it).
    fn set_wallpaper(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let path = self.theming.wallpaper_path.trim().to_string();
        if self.theming.wallpaper_busy || self.theming.apply_busy || self.theming.busy {
            return Task::none();
        }
        if path.is_empty() {
            return Task::none();
        }
        self.theming.wallpaper_busy = true;
        // Leave the confirmation step behind, as the apply path does.
        self.theming.confirm_wallpaper = false;
        self.theming.error = None;
        self.theming.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::ThemingWallpaperFinished(
                epoch,
                client::theming_wallpaper_set(token, path).await,
            )
        })
    }

    fn finish_wallpaper(&mut self, epoch: u64, result: Result<bool, ApiError>) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.theming.wallpaper_busy = false;
        match result {
            Ok(palette_ready) => {
                self.theming.message = Some(if palette_ready {
                    "Wallpaper set. The theme palette follows the new image.".to_string()
                } else {
                    "Wallpaper set. Wayle has not written its palette yet; the theme updates when it does.".to_string()
                });
                return self.load_theming();
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.theming.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Discover `/var/log` and tail the most recent file.
    fn load_logs(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.logs.busy {
            return Task::none();
        }
        self.logs.busy = true;
        self.logs.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::LogsListLoaded(epoch, client::log_list(token).await) })
    }

    fn finish_logs_list(
        &mut self,
        epoch: u64,
        result: Result<Vec<LogFile>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(files) => {
                self.logs.files = files;
                if self.logs.selected.is_none() {
                    // Most recent first (server sorts by mtime desc).
                    self.logs.selected = self.logs.files.first().map(|f| f.path.clone());
                }
                if self.logs.selected.is_some() {
                    return self.tail_log();
                }
                self.logs.busy = false;
            }
            Err(error) => {
                self.logs.busy = false;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.logs.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn select_log_file(&mut self, index: usize) -> Task<Message> {
        let Some(file) = self.logs.files.get(index).map(|f| f.path.clone()) else {
            return Task::none();
        };
        if self.logs.selected.as_deref() == Some(file.as_str()) || self.logs.busy {
            return Task::none();
        }
        self.logs.selected = Some(file);
        self.logs.content.clear();
        self.logs.start = 0;
        self.logs.end = 0;
        self.logs.size = 0;
        self.logs.has_before = false;
        self.logs.hits.clear();
        self.logs.message = None;
        self.tail_log()
    }

    /// Read the last `count` lines of the selected file (baseline/re-tail).
    fn tail_log(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(file) = self.logs.selected.clone() else {
            self.logs.busy = false;
            return Task::none();
        };
        self.logs.busy = true;
        self.logs.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        let lines = self.logs.count;
        Task::future(async move {
            let result = client::log_read(token, file.clone(), lines, LogCursor::End).await;
            Message::LogsReadLoaded(epoch, file, LogPhase::Tail, result)
        })
    }

    fn apply_log_lines(&mut self) -> Task<Message> {
        let parsed = self.logs.lines_input.trim().parse::<u32>().ok();
        let Some(count) = parsed else {
            self.logs.error = Some("Line count must be a number.".into());
            return Task::none();
        };
        if !(1..=ursine_api::max_log_lines()).contains(&count) {
            self.logs.error = Some(format!(
                "Line count must be between 1 and {}.",
                ursine_api::max_log_lines()
            ));
            return Task::none();
        }
        self.logs.count = count;
        self.logs.error = None;
        self.tail_log()
    }

    fn load_previous_log(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.logs.busy || self.logs.start == 0 {
            return Task::none();
        }
        let Some(file) = self.logs.selected.clone() else {
            return Task::none();
        };
        self.logs.busy = true;
        self.logs.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        let lines = self.logs.count;
        let before = self.logs.start;
        Task::future(async move {
            let result = client::log_read(
                token,
                file.clone(),
                lines,
                LogCursor::Before { offset: before },
            )
            .await;
            Message::LogsReadLoaded(epoch, file, LogPhase::Previous, result)
        })
    }

    /// One follow poll: forward read from the last byte we hold.
    fn follow_log_poll(&self) -> Task<Message> {
        if !self.logs.follow || self.logs.busy {
            return Task::none();
        }
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(file) = self.logs.selected.clone() else {
            return Task::none();
        };
        let token = session.token.clone();
        let epoch = self.epoch;
        let lines = self.logs.count;
        let from = self.logs.end;
        Task::future(async move {
            // tail -f cadence: chained by the Follow handler.
            tokio::time::sleep(std::time::Duration::from_millis(700)).await;
            let result =
                client::log_read(token, file.clone(), lines, LogCursor::From { offset: from })
                    .await;
            Message::LogsReadLoaded(epoch, file, LogPhase::Follow, result)
        })
    }

    fn finish_log_read(
        &mut self,
        epoch: u64,
        file: &str,
        phase: LogPhase,
        result: Result<LogChunk, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        // Stale response for another file (user switched while in flight).
        if self.logs.selected.as_deref() != Some(file) {
            return Task::none();
        }
        // A jump/previous read went out while this follow poll was in
        // flight: its stale append would regress `end` — drop it.
        if phase == LogPhase::Follow && self.logs.busy {
            return Task::none();
        }
        let chunk = match result {
            Ok(chunk) => chunk,
            Err(error) => {
                self.logs.busy = false;
                self.logs.follow = false;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.logs.error = Some(friendly(&error));
                return Task::none();
            }
        };
        // Rotation/truncation detected mid-follow: reset with a full tail.
        if phase == LogPhase::Follow && chunk.size < self.logs.size {
            return self.tail_log();
        }
        let mut snap = Task::none();
        match phase {
            LogPhase::Tail => {
                self.logs.content = chunk.content;
                self.logs.start = chunk.start;
                self.logs.end = chunk.end;
                self.logs.size = chunk.size;
                self.logs.has_before = chunk.has_before;
                self.logs.busy = false;
            }
            LogPhase::Previous => {
                // Prepend the older chunk above what we already hold.
                self.logs.content = format!("{}{}", chunk.content, self.logs.content);
                self.logs.start = chunk.start;
                self.logs.has_before = chunk.has_before;
                self.logs.busy = false;
            }
            LogPhase::Follow => {
                let appended = !chunk.content.is_empty();
                if appended {
                    self.logs.content.push_str(&chunk.content);
                    snap = Task::batch([Self::snap_logs_bottom()]);
                }
                self.logs.end = chunk.end;
                self.logs.size = chunk.size;
                self.logs.has_before = self.logs.has_before || chunk.has_before;
            }
        }
        // Keep the tail -f chain alive while follow stays on this screen
        // (a fresh Tail also hands over to the chain when follow is on).
        if self.logs.follow && self.screen == Screen::Logs && self.session.is_some() {
            return Task::batch([snap, self.follow_log_poll()]);
        }
        snap
    }

    /// Snap the log box to the bottom (new lines stay visible in follow).
    fn snap_logs_bottom() -> Task<Message> {
        iced::widget::operation::snap_to(
            iced::widget::Id::new(LOGS_SCROLL_ID),
            scrollable::RelativeOffset {
                x: None,
                y: Some(1.0),
            },
        )
    }

    /// Substring search over the selected file (whole file, capped scan).
    fn run_log_search(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(file) = self.logs.selected.clone() else {
            return Task::none();
        };
        let query = self.logs.search_input.trim().to_string();
        if query.is_empty() || self.logs.searching {
            return Task::none();
        }
        self.logs.searching = true;
        self.logs.error = None;
        self.logs.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = client::log_search(
                token,
                file.clone(),
                query,
                ursine_api::default_log_search_limit(),
            )
            .await;
            Message::LogSearchLoaded(epoch, file, result)
        })
    }

    fn finish_log_search(
        &mut self,
        epoch: u64,
        file: &str,
        result: Result<LogSearchResult, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.logs.searching = false;
        // Results belong to the file they were asked for.
        if self.logs.selected.as_deref() != Some(file) {
            return Task::none();
        }
        match result {
            Ok(found) => {
                let empty = found.hits.is_empty();
                let truncated = found.truncated_scan;
                let count = found.hits.len();
                self.logs.hits = found.hits;
                // The scan bound is reported even with zero hits (a "clean
                // miss" may simply be past the 4 MiB window).
                self.logs.message = if truncated {
                    Some(format!(
                        "Search stopped at 4 MiB ({count} matches in the scanned range)."
                    ))
                } else if empty {
                    Some("No matches.".into())
                } else {
                    Some(format!("{count} matches."))
                };
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.logs.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Load the chunk that contains the hit (same replace path as a tail).
    fn jump_log_hit(&mut self, index: usize) -> Task<Message> {
        if self.logs.busy {
            return Task::none();
        }
        let Some(hit) = self.logs.hits.get(index).cloned() else {
            return Task::none();
        };
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(file) = self.logs.selected.clone() else {
            return Task::none();
        };
        self.logs.busy = true;
        self.logs.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        let lines = self.logs.count;
        Task::future(async move {
            let result = client::log_read(
                token,
                file.clone(),
                lines,
                LogCursor::From { offset: hit.offset },
            )
            .await;
            // Tail phase replaces the body with the chunk (offset-anchored).
            Message::LogsReadLoaded(epoch, file, LogPhase::Tail, result)
        })
    }

    /// Load the session user's crontab into the editor.
    fn load_crontab(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.crontab.busy || self.crontab.action_busy {
            return Task::none();
        }
        self.crontab.busy = true;
        self.crontab.error = None;
        self.crontab.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::CrontabLoaded(epoch, client::crontab_get(token).await) })
    }

    fn finish_crontab_loaded(
        &mut self,
        epoch: u64,
        result: Result<CrontabView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        // A save is in flight: a late get must not overwrite the editor
        // with pre-save content.
        if self.crontab.action_busy {
            return Task::none();
        }
        self.crontab.busy = false;
        match result {
            Ok(view) => {
                self.crontab.had_crontab = view.crontab.is_some();
                let body = view.crontab.unwrap_or_default();
                self.crontab.editor = iced::widget::text_editor::Content::with_text(&body);
                self.crontab.body = body;
                self.crontab.loaded = true;
                self.crontab.confirm = false;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.crontab.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn save_crontab(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.crontab.action_busy || self.crontab.busy {
            return Task::none();
        }
        self.crontab.body = self.crontab.editor.text();
        let content = self.crontab.body.clone();
        self.crontab.action_busy = true;
        self.crontab.confirm = false;
        self.crontab.error = None;
        self.crontab.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::CrontabSaved(epoch, client::crontab_set(token, content).await)
        })
    }

    fn finish_crontab_saved(
        &mut self,
        epoch: u64,
        result: Result<CrontabView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.crontab.action_busy = false;
        match result {
            Ok(view) => {
                self.crontab.had_crontab = view.crontab.is_some();
                let body = view.crontab.unwrap_or_default();
                self.crontab.editor = iced::widget::text_editor::Content::with_text(&body);
                self.crontab.body = body;
                self.crontab.loaded = true;
                self.crontab.message = Some("Crontab saved.".into());
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.crontab.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Load `/etc/booster.yaml` (plus the chain step preview).
    fn load_tracee(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.tracee.busy {
            return Task::none();
        }
        self.tracee.busy = true;
        self.tracee.error = None;
        let token = session.token.clone();
        let status_token = token.clone();
        let epoch = self.epoch;
        let status = Task::future(async move {
            Message::TraceeLoaded(epoch, client::tracee_status(status_token).await)
        });
        Task::batch([status, self.tracee_events_task(token)])
    }

    /// Reload the event list with the current show-all and filter choices.
    fn reload_tracee_events(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        self.tracee.error = None;
        let token = session.token.clone();
        self.tracee_events_task(token)
    }

    fn tracee_events_task(&self, token: SessionToken) -> Task<Message> {
        let epoch = self.epoch;
        let detections_only = !self.tracee.show_all;
        let contains = Some(self.tracee.filter.clone()).filter(|text| !text.is_empty());
        Task::future(async move {
            Message::TraceeEventsLoaded(
                epoch,
                client::tracee_events(token, detections_only, contains).await,
            )
        })
    }

    fn finish_tracee_status(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::TraceeStatus, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.tracee.busy = false;
        match result {
            Ok(status) => self.tracee.status = Some(status),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.tracee.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_tracee_events(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::TraceeEvents, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.tracee.busy = false;
        match result {
            Ok(page) => {
                self.tracee.events = page.events;
                self.tracee.truncated = page.truncated;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.tracee.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_booster(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.booster.busy || self.booster.action_busy {
            return Task::none();
        }
        self.booster.busy = true;
        self.booster.error = None;
        self.booster.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::BoosterLoaded(epoch, client::booster_config_get(token).await)
        })
    }

    fn finish_booster_loaded(
        &mut self,
        epoch: u64,
        result: Result<BoosterConfig, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        // A save/regenerate is in flight: a late get must not clobber it.
        if self.booster.action_busy {
            return Task::none();
        }
        self.booster.busy = false;
        match result {
            Ok(config) => {
                self.booster.apply_config(config);
                self.booster.regen_confirm = false;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.booster.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn save_booster(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.booster.action_busy || self.booster.busy {
            return Task::none();
        }
        let patch = self.booster.build_patch();
        self.booster.action_busy = true;
        self.booster.save_confirm = false;
        self.booster.error = None;
        self.booster.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::BoosterSaved(epoch, client::booster_config_set(token, patch).await)
        })
    }

    fn finish_booster_saved(
        &mut self,
        epoch: u64,
        result: Result<BoosterConfig, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.booster.action_busy = false;
        match result {
            Ok(config) => {
                self.booster.apply_config(config);
                self.booster.message = Some("Config saved.".into());
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.booster.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn regenerate_booster(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.booster.action_busy || self.booster.busy {
            return Task::none();
        }
        self.booster.action_busy = true;
        self.booster.regen_confirm = false;
        self.booster.error = None;
        self.booster.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::BoosterRegenFinished(epoch, client::booster_regenerate(token).await)
        })
    }

    fn finish_booster_regen(
        &mut self,
        epoch: u64,
        result: Result<BoosterRegenerateReport, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.booster.action_busy = false;
        match result {
            Ok(report) => {
                self.booster.output = Some((report.step, report.output));
                self.booster.message = Some("Initramfs regenerated.".into());
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.booster.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Read the audit status and the `aureport` tables (read-only screen).
    fn load_auditd(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.auditd.busy {
            return Task::none();
        }
        self.auditd.busy = true;
        self.auditd.error = None;
        self.auditd.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::AuditdLoaded(epoch, client::auditd_overview(token).await) },
        )
    }

    fn finish_auditd_loaded(
        &mut self,
        epoch: u64,
        result: Result<(ursine_api::AuditdStatus, ursine_api::AuditdReport), ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.auditd.busy = false;
        match result {
            Ok((status, report)) => self.auditd.apply_overview(status, report),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.auditd.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Search the audit logs with the form values (blank fields are skipped).
    fn run_auditd_search(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.auditd.searching {
            return Task::none();
        }
        let (key, message_type, since) = crate::auditd::query_from(
            &self.auditd.key_input,
            &self.auditd.type_input,
            self.auditd.since_index,
        );
        self.auditd.searching = true;
        self.auditd.error = None;
        let token = session.token.clone();
        let failed_only = self.auditd.failed_only;
        let epoch = self.epoch;
        Task::future(async move {
            Message::AuditSearchLoaded(
                epoch,
                client::auditd_search(token, key, message_type, since, failed_only).await,
            )
        })
    }

    fn finish_auditd_search(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::AuditdSearch, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.auditd.searching = false;
        match result {
            Ok(search) => self.auditd.events = Some(search),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.auditd.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Read the lynis report (no job: a plain read of the report file).
    fn load_lynis(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.lynis.busy || self.lynis.action_busy {
            return Task::none();
        }
        self.lynis.busy = true;
        self.lynis.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::LynisLoaded(epoch, client::lynis_report(token).await) })
    }

    fn finish_lynis_loaded(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::LynisReport, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.lynis.busy = false;
        match result {
            Ok(report) => self.lynis.report = Some(report),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.lynis.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// "Run audit now": asks the daemon for the audit job; its output then
    /// shows in the shared job dialog, and the report reloads at the end.
    fn start_lynis_audit(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.lynis.busy || self.lynis.action_busy {
            return Task::none();
        }
        self.lynis.action_busy = true;
        self.lynis.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::LynisAuditStarted(epoch, client::lynis_audit(token).await) },
        )
    }

    fn finish_lynis_audit_started(
        &mut self,
        epoch: u64,
        result: Result<String, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(job_id) => self.track_job(JobOrigin::Lynis, job_id, "Security audit".into(), true),
            Err(error) => {
                self.lynis.action_busy = false;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.lynis.error = Some(friendly(&error));
                Task::none()
            }
        }
    }

    /// Load the `AppArmor` view (status + files + notifications state).
    fn load_aide(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.aide.busy || self.aide.action_busy {
            return Task::none();
        }
        self.aide.busy = true;
        self.aide.error = None;
        self.aide.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move { Message::AideLoaded(epoch, client::aide_status(token).await) })
    }

    fn finish_aide_loaded(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::AideStatus, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch || self.aide.action_busy {
            return Task::none();
        }
        self.aide.busy = false;
        match result {
            Ok(status) => self.aide.apply_status(status),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.aide.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Start a check, create or update job; the job id is tracked on success.
    fn run_aide_op(&mut self, op: AideOp) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.aide.action_busy || self.aide.busy {
            return Task::none();
        }
        self.aide.action_busy = true;
        self.aide.pending_update = false;
        self.aide.error = None;
        self.aide.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let action = match op {
                AideOp::Check => Action::AideCheck,
                AideOp::Create => Action::AideInit,
                AideOp::Update => Action::AideUpdate,
            };
            let result = client::call(token, ModuleId::Aide, action, None).await;
            Message::AideOpStarted(epoch, op, result)
        })
    }

    fn finish_aide_started(
        &mut self,
        epoch: u64,
        op: AideOp,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(value) => {
                if let Some(job_id) = value
                    .get("job_id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
                {
                    // Busy stays on until the tracked job reports done.
                    self.aide.message = Some(format!("{}: started", op.label()));
                    return self.track_job(JobOrigin::Aide, job_id, op.label().to_string(), true);
                }
                self.aide.action_busy = false;
            }
            Err(error) => {
                self.aide.action_busy = false;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.aide.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_apparmor(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.apparmor.busy || self.apparmor.action_busy {
            return Task::none();
        }
        self.apparmor.busy = true;
        self.apparmor.error = None;
        self.apparmor.message = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::ApparmorLoaded(epoch, client::apparmor_status(token).await) },
        )
    }

    fn finish_apparmor_loaded(
        &mut self,
        epoch: u64,
        result: Result<ApparmorView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        if self.apparmor.action_busy {
            return Task::none();
        }
        self.apparmor.busy = false;
        match result {
            Ok(view) => self.apparmor.apply_view(view),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.apparmor.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn select_apparmor_file(&mut self, path: String) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.apparmor.busy || self.apparmor.action_busy {
            return Task::none();
        }
        self.apparmor.selected = Some(path.clone());
        self.apparmor.action_busy = true;
        self.apparmor.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::ApparmorProfileLoaded(epoch, client::apparmor_profile_get(token, path).await)
        })
    }

    fn finish_apparmor_profile(
        &mut self,
        epoch: u64,
        result: Result<ApparmorProfileFile, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.apparmor.action_busy = false;
        match result {
            Ok(file) => self.apparmor.apply_profile(file),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.apparmor.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn run_apparmor_op(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(op) = self.apparmor.pending.clone() else {
            return Task::none();
        };
        if self.apparmor.action_busy || self.apparmor.busy {
            return Task::none();
        }
        self.apparmor.action_busy = true;
        self.apparmor.pending = None;
        self.apparmor.error = None;
        self.apparmor.message = None;
        // Fresh buffer: edits made while the confirmation was open are
        // what gets written, not a stale snapshot.
        let fresh_content = self.apparmor.editor.text();
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = match op {
                ApparmorOp::SetMode { path, mode } => {
                    client::apparmor_set_mode(token, path, mode).await
                }
                ApparmorOp::Load { path } => client::apparmor_load(token, path).await,
                ApparmorOp::Remove { path } => client::apparmor_remove(token, path).await,
                ApparmorOp::ReloadAll => client::apparmor_reload_all(token).await,
                ApparmorOp::RemoveUnknown => client::apparmor_remove_unknown(token).await,
                ApparmorOp::Save { path } => {
                    client::apparmor_profile_set(token, path, fresh_content).await
                }
                ApparmorOp::NotificationsEnable => {
                    client::apparmor_notifications_enable(token).await
                }
                ApparmorOp::Cleanprof { name } => client::apparmor_cleanprof(token, name).await,
                ApparmorOp::Autodep { path } => client::apparmor_autodep(token, path).await,
            };
            Message::ApparmorOpFinished(epoch, result)
        })
    }

    fn finish_apparmor_op(
        &mut self,
        epoch: u64,
        result: Result<ApparmorView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.apparmor.action_busy = false;
        match result {
            Ok(view) => {
                self.apparmor.apply_view(view);
                self.apparmor.message = Some("Done.".into());
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.apparmor.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn run_apparmor_check(&mut self, path: String) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.apparmor.action_busy || self.apparmor.busy {
            return Task::none();
        }
        self.apparmor.action_busy = true;
        self.apparmor.error = None;
        self.apparmor.output = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::ApparmorCheckFinished(epoch, client::apparmor_check(token, path).await)
        })
    }

    fn finish_apparmor_check(
        &mut self,
        epoch: u64,
        result: Result<ApparmorCheck, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.apparmor.action_busy = false;
        match result {
            Ok(check) => self.apparmor.apply_check(check),
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.apparmor.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn run_apparmor_query(&mut self, query: ApparmorQuery) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.apparmor.action_busy || self.apparmor.busy {
            return Task::none();
        }
        self.apparmor.action_busy = true;
        self.apparmor.error = None;
        self.apparmor.output = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            let result = match query {
                ApparmorQuery::Unconfined => client::apparmor_unconfined(token).await,
                ApparmorQuery::FeaturesAbi => client::apparmor_features_abi(token).await,
                ApparmorQuery::Decode(hex) => client::apparmor_decode(token, hex).await,
                ApparmorQuery::Easyprof {
                    binary,
                    template,
                    policy_groups,
                    template_vars,
                } => {
                    client::apparmor_easyprof(token, binary, template, policy_groups, template_vars)
                        .await
                }
                ApparmorQuery::EasyprofList(what) => {
                    client::apparmor_easyprof_list(token, what).await
                }
            };
            Message::ApparmorQueryFinished(epoch, result)
        })
    }

    fn finish_apparmor_query(
        &mut self,
        epoch: u64,
        result: Result<ApparmorOutput, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.apparmor.action_busy = false;
        match result {
            Ok(output) => {
                self.apparmor.output = Some(("Output".to_string(), output.output));
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.apparmor.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn network_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<ursine_api::NetworkView, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.network.action_busy {
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.network.action_busy = true;
        self.network.error = None;
        Task::future(async move { Message::NetworkActionFinished(epoch, label, future.await) })
    }

    /// IPv4 apply reply: success closes the editor, an error keeps it
    /// open with the typed input intact.
    fn finish_network_ipv4(
        &mut self,
        epoch: u64,
        result: Result<ursine_api::NetworkView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.network.action_busy = false;
        match result {
            Ok(view) => {
                self.network.apply(view);
                self.network.message = Some("IPv4 settings applied.".into());
                self.network.ipv4 = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.network.error = Some(friendly(&error));
                if let Some(form) = self.network.ipv4.as_mut() {
                    form.confirm = false;
                }
            }
        }
        Task::none()
    }

    fn finish_network_action(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<ursine_api::NetworkView, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.network.action_busy = false;
        match result {
            Ok(view) => {
                self.network.apply(view);
                self.network.message = Some(label.to_string());
                self.network.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.network.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn sign_in(&mut self) -> Task<Message> {
        if self.login.busy {
            return Task::none();
        }
        let user = self.login.user.trim().to_string();
        if user.is_empty() {
            self.login.error = Some("Enter a user name.".to_string());
            return Task::none();
        }

        self.login.busy = true;
        self.login.error = None;
        let password = self.login.password.clone();

        Task::future(async move { Message::SignInResult(client::auth(user, password).await) })
    }

    fn finish_sign_in(&mut self, result: Result<AuthSession, ApiError>) -> Task<Message> {
        self.login.busy = false;

        match result {
            Ok(auth) => {
                let user = self.login.user.trim().to_string();
                // The password is no longer needed once the daemon issued a token.
                self.login.password.clear();
                self.login.error = None;
                self.screen = Screen::Home;
                self.epoch = self.epoch.wrapping_add(1);
                self.store = StoreState::default();
                self.store.as_user_input.clone_from(&user);
                self.users = UsersState::default();
                self.niri = NiriState::default();
                self.packages = PackagesState::default();
                self.printers = PrintersState::default();
                self.scanners = ScannersState::default();
                self.firewall = FirewallState::default();
                self.services = ServicesState::default();
                self.disks = DisksState::default();
                self.bluetooth = BluetoothState::default();
                self.network = NetworkState::default();
                self.theming = ThemingState::default();
                self.home.user.clone_from(&user);
                self.home.busy = true;
                self.home.error = None;

                let token = auth.token.clone();
                self.session = Some(Session {
                    token: auth.token,
                    expires_in_secs: auth.expires_in_secs,
                });
                Task::batch(vec![
                    self.load_capabilities(token.clone(), Action::List),
                    self.load_status(token),
                    self.load_modules_config(),
                ])
            }
            Err(error) => {
                // Do not retain a rejected password while the user reads error.
                self.login.password.clear();
                self.login.error = Some(friendly(&error));
                // Ready for the retry without a click.
                iced::widget::operation::focus::<Message>(self.login.password_id.clone())
            }
        }
    }

    fn load_capabilities(&self, token: SessionToken, action: Action) -> Task<Message> {
        let epoch = self.epoch;
        Task::future(async move {
            match client::call(token, ModuleId::Capabilities, action, None).await {
                Ok(value) => match serde_json::from_value::<Vec<CapabilityReport>>(value) {
                    Ok(reports) => Message::CapabilitiesLoaded(epoch, Ok(reports)),
                    Err(error) => Message::CapabilitiesLoaded(
                        epoch,
                        Err(ApiError::internal(format!(
                            "cannot read the capability report: {error}"
                        ))),
                    ),
                },
                Err(error) => Message::CapabilitiesLoaded(epoch, Err(error)),
            }
        })
    }

    fn load_status(&self, token: SessionToken) -> Task<Message> {
        let epoch = self.epoch;
        Task::future(
            async move { Message::StatusLoaded(epoch, client::system_status(token).await) },
        )
    }

    fn finish_status(&mut self, epoch: u64, result: Result<client::SystemStatus, ApiError>) {
        if epoch != self.epoch {
            return;
        }
        match result {
            Ok(status) => self.home.status = Some(status),
            Err(error) => {
                if !self.handle_session_error(&error) {
                    self.home.error = Some(friendly(&error));
                }
            }
        }
    }

    fn init_config(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.settings.config_busy {
            return Task::none();
        }
        self.settings.config_busy = true;
        self.settings.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::ConfigInitialized(epoch, client::init_config(token).await) },
        )
    }

    fn refresh_capabilities(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.home.busy {
            return Task::none();
        }
        self.home.busy = true;
        self.home.error = None;
        self.load_capabilities(session.token.clone(), Action::Refresh)
    }

    fn finish_capabilities(&mut self, epoch: u64, result: Result<Vec<CapabilityReport>, ApiError>) {
        if epoch != self.epoch {
            return;
        }
        self.home.busy = false;
        match result {
            Ok(reports) => {
                self.home.caps = reports;
                self.home.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return;
                }
                self.home.error = Some(friendly(&error));
            }
        }
    }

    fn open_settings(&mut self) -> Task<Message> {
        self.screen = Screen::Settings;
        let mut tasks = vec![self.load_modules_config()];
        if self.home.caps.is_empty() && !self.home.busy {
            self.home.busy = true;
            if let Some(session) = &self.session {
                tasks.push(self.load_capabilities(session.token.clone(), Action::List));
            }
        }
        Task::batch(tasks)
    }

    fn load_modules_config(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.settings.config_busy {
            return Task::none();
        }
        self.settings.config_busy = true;
        self.settings.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(
            async move { Message::ConfigLoaded(epoch, client::modules_config(token).await) },
        )
    }

    fn set_module_switch(&mut self, module: ModuleId, value: TriState) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.settings.config_busy {
            return Task::none();
        }
        self.settings.config_busy = true;
        self.settings.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::ModuleSwitchSaved(epoch, client::set_module_switch(token, module, value).await)
        })
    }

    fn finish_config(&mut self, epoch: u64, result: Result<ConfigSnapshot, ApiError>) {
        if epoch != self.epoch {
            return;
        }
        self.settings.config_busy = false;
        match result {
            Ok(snapshot) => {
                self.settings.config = Some(snapshot);
                self.settings.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return;
                }
                self.settings.error = Some(friendly(&error));
            }
        }
    }

    /// Persist the auto-update preference for one package manager.
    fn set_update_auto(&mut self, manager: String, enabled: bool) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.settings.config_busy {
            return Task::none();
        }
        self.settings.config_busy = true;
        self.settings.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        Task::future(async move {
            Message::UpdateAutoSaved(
                epoch,
                client::set_update_auto(token, manager, enabled).await,
            )
        })
    }

    /// On-demand update check for the current apk/flatpak kind (the
    /// manual path when "check automatically" is off).
    fn refresh_package_updates(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(kind) = self.packages.kind else {
            return Task::none();
        };
        if self.packages.updates_checking || self.packages.busy || self.packages.action_busy {
            return Task::none();
        }
        self.packages.updates_checking = true;
        self.packages.error = None;
        let token = session.token.clone();
        let system = self.packages.system;
        let epoch = self.epoch;
        let seq = self.packages.updates_seq;
        match kind {
            PackageKind::Apk => Task::future(async move {
                // The explicit control refreshes the index: a stale cache is
                // exactly what this button exists to fix.
                Message::PackageApkUpdatesLoaded(epoch, seq, client::apk_updates(token, true).await)
            }),
            PackageKind::Flatpak => Task::future(async move {
                Message::PackageFlatpakUpdatesLoaded(
                    epoch,
                    seq,
                    client::flatpak_updates(token, system).await,
                )
            }),
        }
    }

    /// Dry-run the current pattern against the installed list.
    fn request_pattern_preview(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        let Some(kind) = self.packages.kind else {
            return Task::none();
        };
        let pattern = self.packages.pattern.trim().to_string();
        // Blocked clicks answer with a copyable error instead of
        // doing nothing (the old guards returned silently).
        if pattern.is_empty() {
            self.packages.error = Some("Enter a pattern.".into());
            return Task::none();
        }
        if self.packages.busy || self.packages.action_busy {
            self.packages.error = Some("Wait for the current operation to finish.".into());
            return Task::none();
        }
        if self.packages.pending_pattern.is_some() {
            self.packages.error = Some("Finish or cancel the open confirmation first.".into());
            return Task::none();
        }
        self.packages.action_busy = true;
        self.packages.error = None;
        let token = session.token.clone();
        let system = self.packages.system;
        let epoch = self.epoch;
        Task::future(async move {
            let result = match kind {
                PackageKind::Apk => client::apk_remove_regex(token, pattern, true).await,
                PackageKind::Flatpak => {
                    client::flatpak_remove_regex(token, pattern, true, system).await
                }
            };
            Message::PackagePatternPreviewFinished(epoch, result)
        })
    }

    fn finish_pattern_preview(
        &mut self,
        epoch: u64,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        // Clear the busy flag even for a superseded reply: otherwise
        // the pattern flow stays locked on "Wait for the current
        // operation to finish." forever.
        self.packages.action_busy = false;
        if epoch != self.epoch {
            return Task::none();
        }
        match result {
            Ok(value) => {
                // Inline under the Pattern buttons — the result must
                // be visible where the click happened. Flatpak rows carry
                // kind and branch, which the shared summary renders.
                self.packages.pattern_result = Some(crate::store::regex_preview_summary(&value));
                self.packages.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.packages.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    /// Apply the confirmed pattern (fresh dry-run is not needed: the
    /// daemon recomputes the match server-side).
    fn confirm_pattern(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        // Guards BEFORE the take(): a busy system must not swallow the
        // pending confirmation.
        if self.packages.action_busy || self.packages.busy || self.job.is_some() {
            return Task::none();
        }
        if self.packages.kind.is_none() {
            return Task::none();
        }
        let Some((op, pattern)) = self.packages.pending_pattern.take() else {
            return Task::none();
        };
        let kind = self.packages.kind.unwrap_or(PackageKind::Apk);
        self.packages.action_busy = true;
        self.packages.pattern_result = None;
        self.packages.error = None;
        self.packages.message = None;
        let token = session.token.clone();
        let system = self.packages.system;
        let epoch = self.epoch;
        Task::future(async move {
            let result = match (kind, op) {
                (PackageKind::Apk, PatternOp::Remove) => {
                    client::apk_remove_regex(token, pattern, false).await
                }
                (PackageKind::Apk, PatternOp::Upgrade) => {
                    client::apk_upgrade_regex(token, pattern, false).await
                }
                (PackageKind::Flatpak, PatternOp::Remove) => {
                    client::flatpak_remove_regex(token, pattern, false, system).await
                }
                (PackageKind::Flatpak, PatternOp::Upgrade) => {
                    client::flatpak_upgrade_regex(token, pattern, false, system).await
                }
            };
            Message::PackageActionFinished(epoch, "pattern".into(), result)
        })
    }

    /// On-demand nix upgrade check (metadata compare; network-bound).
    fn request_nix_updates(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.store.updates_checking
            || self.store.busy
            || self.store.action_busy
            || !self.store.scope_ready()
        {
            return Task::none();
        }
        self.store.updates_checking = true;
        self.store.error = None;
        let token = session.token.clone();
        let epoch = self.epoch;
        let scope = self.store.current_scope();
        Task::future(async move {
            Message::NixUpdatesLoaded(epoch, scope, client::nix_list_updates(token).await)
        })
    }

    fn finish_nix_updates(
        &mut self,
        epoch: u64,
        scope: StoreScope,
        result: Result<ursine_api::NixUpdates, ApiError>,
    ) -> Task<Message> {
        // A reply from another scope must never repopulate the count
        // (tuple binding consumes the owned message payload).
        let (reply_scope, current) = (scope, self.store.current_scope());
        if epoch != self.epoch || reply_scope != current {
            return Task::none();
        }
        self.store.updates_checking = false;
        match result {
            Ok(updates) => {
                self.store.nix_updates = Some(updates);
                self.store.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.store.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn load_store(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.store.busy || self.store.action_busy {
            return Task::none();
        }
        let scope = self.store.current_scope();
        let epoch = self.epoch;
        self.store.busy = true;
        self.store.error = None;
        // A refresh returns the view to the installed profile: a
        // completed search must not keep the list pinned to results.
        self.store.search_results.clear();
        self.store.search_done = false;
        self.store.search_truncated = false;
        self.store.search_error = None;
        // Keys and page must follow the source swap: stale keys
        // silently drop rows when zipped against the new source.
        self.store.rebuild_filter_keys();
        self.store.installed_page = 0;
        let token = session.token.clone();
        let repos_token = token.clone();
        let as_user = scope.as_user();
        let repos_as_user = scope.as_user();
        let repos_seq = self.store.repo_seq;
        let repos_system = self.store.system;
        let snapshot = Task::future(async move {
            Message::StoreLoaded(epoch, scope, client::store_snapshot(token, as_user).await)
        });
        let repos = Task::future(async move {
            Message::StoreReposLoaded(
                epoch,
                repos_seq,
                client::nix_repositories(repos_token, repos_system, repos_as_user).await,
            )
        });
        let mut tasks = vec![snapshot, repos];
        if self.store.users.is_empty() {
            let users_token = session.token.clone();
            tasks.push(Task::future(async move {
                Message::StoreUsersLoaded(epoch, client::login_users(users_token).await)
            }));
        }
        let auto_nix = self
            .settings
            .config
            .as_ref()
            .map_or_else(UpdatesAuto::default, |config| config.updates)
            .nix;
        if auto_nix {
            self.store.updates_checking = true;
            let updates_token = session.token.clone();
            // Fresh capture: `scope` itself was moved into the snapshot task.
            let nix_scope = self.store.current_scope();
            tasks.push(Task::future(async move {
                Message::NixUpdatesLoaded(
                    epoch,
                    nix_scope,
                    client::nix_list_updates(updates_token).await,
                )
            }));
        }
        Task::batch(tasks)
    }

    /// One registry mutation (add/remove) with the store busy flags.
    fn store_repo_action(
        &mut self,
        label: &str,
        future: impl std::future::Future<Output = Result<Vec<ursine_api::NixRepository>, ApiError>>
            + Send
            + 'static,
    ) -> Task<Message> {
        let Some(_session) = &self.session else {
            return Task::none();
        };
        if self.store.action_busy || self.store.search_busy {
            return Task::none();
        }
        let label = label.to_string();
        let epoch = self.epoch;
        self.store.action_busy = true;
        self.store.action_label = Some(label.clone());
        self.store.action_started = Some(std::time::Instant::now());
        self.store.error = None;
        Task::future(async move { Message::StoreRepoFinished(epoch, label, future.await) })
    }

    fn finish_store_repo(
        &mut self,
        epoch: u64,
        label: &str,
        result: Result<Vec<ursine_api::NixRepository>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.store.action_busy = false;
        self.store.action_started = None;
        match result {
            Ok(repositories) => {
                self.store.repositories = repositories;
                self.store.repo_seq = self.store.repo_seq.wrapping_add(1);
                self.store.revalidate_search_repo();
                self.store.action_message = Some(label.to_string());
                self.store.repo_name.clear();
                self.store.repo_url.clear();
                self.store.pending_repo_remove = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.store.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_store_repos(
        &mut self,
        epoch: u64,
        seq: u64,
        result: Result<Vec<ursine_api::NixRepository>, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        if seq != self.store.repo_seq {
            // A registry mutation finished while this list was in flight:
            // its reply predates the mutation and must not win.
            return Task::none();
        }
        match result {
            Ok(repositories) => self.store.repositories = repositories,
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                // Registry listing is secondary: keep the store usable.
                self.store.repositories.clear();
                self.store.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn finish_store(
        &mut self,
        epoch: u64,
        scope: StoreScope,
        result: Result<client::StoreSnapshot, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        self.store.busy = false;
        if !scope.matches(self.store.target_user().as_deref()) {
            return Task::none();
        }
        match result {
            Ok(snapshot) => {
                // A scope switch invalidates the last dry-run count.
                if self.store.loaded_scope.as_user() != scope.as_user() {
                    self.store.nix_updates = None;
                    self.store.updates_checking = false;
                }
                self.store.packages = snapshot.packages;
                self.store.rebuild_filter_keys();
                self.store.generations = snapshot.generations;
                // A shorter history must not leave the page past its end.
                self.store.generations_page = 0;
                self.store.loaded_scope = scope;
                self.store.error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                self.store.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn search_store(&mut self) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if self.store.search_busy {
            return Task::none();
        }
        let query = self.store.search_query.trim().to_string();
        if query.is_empty() {
            self.store.search_error = Some("Enter a package name.".to_string());
            return Task::none();
        }

        let seq = self.store.begin_search();
        let token = session.token.clone();
        let scope = self.store.current_scope();
        let epoch = self.epoch;
        let as_user = scope.as_user();
        let mut repo = self.store.search_repo.trim().to_string();
        if repo.is_empty() {
            repo = "nixpkgs".to_string();
        }
        Task::future(async move {
            Message::StoreSearchLoaded(
                epoch,
                seq,
                scope,
                client::search(token, query, Some(repo), as_user).await,
            )
        })
    }

    fn finish_store_search(
        &mut self,
        epoch: u64,
        seq: u64,
        scope: &StoreScope,
        result: Result<SearchPage, ApiError>,
    ) {
        if epoch != self.epoch || !self.store.search_is_current(seq) {
            return;
        }
        self.store.search_busy = false;
        if !scope.matches(self.store.target_user().as_deref()) {
            return;
        }
        match result {
            Ok(page) => {
                self.store.search_results = page.results;
                self.store.search_truncated = page.truncated;
                self.store.search_done = true;
                self.store.search_open = true;
                self.store.search_page = 0;
                self.store.search_error = None;
            }
            Err(error) => {
                if self.handle_session_error(&error) {
                    return;
                }
                self.store.search_error = Some(friendly(&error));
            }
        }
    }

    fn request_store_action(&mut self, action: StoreAction) -> Task<Message> {
        // Acting from the browser closes it: the confirmation (or the
        // job panel) lives on the page underneath.
        self.store.list_browser = false;
        if self.store.pending.is_some() {
            self.store.error = Some(
                "Finish or cancel the open confirmation before starting another action.".into(),
            );
            return Task::none();
        }
        if !self.store.can_run(&action) {
            self.store.error = Some(if action.uses_profile() {
                "Refresh the target profile before acting on it.".into()
            } else {
                "Wait for the current operation to finish.".into()
            });
            return Task::none();
        }
        if let Some(package) = match &action {
            StoreAction::Install(package)
            | StoreAction::Upgrade(package)
            | StoreAction::Remove(package) => Some(package.as_str()),
            _ => None,
        } {
            if package.trim().is_empty() {
                self.store.error = Some("Enter a package name.".to_string());
                return Task::none();
            }
            if let Err(error) = validate_installable(package) {
                self.store.error = Some(friendly(&error));
                return Task::none();
            }
        }
        let scope = self.store.current_scope();
        // A regex APPLY makes the old inline preview stale.
        if matches!(
            action,
            StoreAction::RemoveRegex { dry_run: false, .. }
                | StoreAction::UpgradeRegex { dry_run: false, .. }
        ) {
            self.store.pattern_result = None;
        }
        if action.requires_confirmation_in(&scope) {
            self.store.pending = Some(PendingStoreAction { action, scope });
            return Task::none();
        }
        self.run_store_action(action, scope)
    }

    fn run_store_action(&mut self, action: StoreAction, scope: StoreScope) -> Task<Message> {
        let Some(session) = &self.session else {
            return Task::none();
        };
        if !self.store.can_run(&action) {
            self.store.error = Some("Wait for the current operation to finish.".into());
            return Task::none();
        }
        if self.job.is_some() {
            // One tracked job at a time across all package tabs.
            self.store.error = Some("Wait for the running package operation to finish.".into());
            return Task::none();
        }
        if action.uses_profile() && !scope.matches(self.store.target_user().as_deref()) {
            self.store.error = Some("Target user changed. Refresh and try again.".into());
            return Task::none();
        }

        self.store.action_busy = true;
        self.store.action_label = Some(action.progress_label());
        self.store.action_started = Some(std::time::Instant::now());
        self.store.action_message = None;
        self.store.error = None;
        self.store.pending = None;

        let token = session.token.clone();
        let epoch = self.epoch;
        // GC is system-wide: never attach a profile identity to it.
        let as_user = if action.uses_profile() {
            scope.as_user()
        } else {
            None
        };
        let api = action.api();
        let timeout = action.timeout();
        Task::future(async move {
            let result = client::package_call(token, api, as_user, timeout).await;
            Message::StoreActionFinished(epoch, action, scope, result)
        })
    }

    fn finish_store_action(
        &mut self,
        epoch: u64,
        action: &StoreAction,
        scope: &StoreScope,
        result: Result<serde_json::Value, ApiError>,
    ) -> Task<Message> {
        if epoch != self.epoch {
            return Task::none();
        }
        let scope_changed =
            action.uses_profile() && !scope.matches(self.store.target_user().as_deref());
        let is_preview = matches!(action, StoreAction::PruneGenerations { dry_run: true, .. });
        if scope_changed {
            self.store.action_busy = false;
            self.store.action_label = None;
            self.store.action_started = None;
            // Never write state derived from another profile. Drop the stale
            // preview and any message the user could mistake for current.
            self.store.prune_preview = None;
            self.store.action_message = None;
            self.store.error = Some("Target user changed; result discarded.".into());
            return Task::none();
        }
        match result {
            Ok(value) => {
                if let Some(job_id) = value
                    .get("job_id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
                {
                    // Busy stays on until the tracked job reports done.
                    if !is_preview {
                        self.store.prune_preview = None;
                    }
                    let label = action.target_label(scope);
                    self.store.action_message = Some(format!("{label}: started"));
                    return self.track_job(
                        JobOrigin::Store,
                        job_id,
                        label,
                        action.reloads_profile(),
                    );
                }
                self.store.action_busy = false;
                self.store.action_label = None;
                self.store.action_started = None;
                if let StoreAction::PruneGenerations {
                    keep,
                    dry_run: true,
                    ..
                } = &action
                {
                    // Bind apply to the exact preview the user saw.
                    self.store.prune_preview = Some(crate::store::PrunePreview {
                        keep: *keep,
                        current: value
                            .get("current")
                            .and_then(serde_json::Value::as_u64)
                            .and_then(|current| u32::try_from(current).ok()),
                        would_delete: value
                            .get("would_delete")
                            .and_then(serde_json::Value::as_array)
                            .map(|list| {
                                list.iter()
                                    .filter_map(serde_json::Value::as_u64)
                                    .filter_map(|value| u32::try_from(value).ok())
                                    .collect()
                            })
                            .unwrap_or_default(),
                    });
                } else {
                    // Any other completed action can move generations.
                    self.store.prune_preview = None;
                }
                if matches!(
                    action,
                    StoreAction::RemoveRegex { dry_run: true, .. }
                        | StoreAction::UpgradeRegex { dry_run: true, .. }
                ) {
                    // Regex previews render inline under the Pattern
                    // buttons (same shape as apk/flatpak).
                    self.store.pattern_result = Some(crate::store::summarize(action, &value));
                } else {
                    self.store.action_message = Some(format!(
                        "{}: {}",
                        action.target_label(scope),
                        crate::store::summarize(action, &value)
                    ));
                }
                if action.reloads_profile() {
                    return self.load_store();
                }
            }
            Err(error) => {
                self.store.action_busy = false;
                self.store.action_label = None;
                self.store.action_started = None;
                if self.handle_session_error(&error) {
                    return Task::none();
                }
                if !is_preview {
                    self.store.prune_preview = None;
                }
                self.store.error = Some(friendly(&error));
            }
        }
        Task::none()
    }

    fn parsed_generation(&self) -> Result<Option<u32>, String> {
        let raw = self.store.generation_input.trim();
        if raw.is_empty() {
            return Ok(None);
        }
        raw.parse::<u32>()
            .map(Some)
            .map_err(|_| "Generation must be a whole number.".to_string())
    }

    fn request_rollback(&mut self) -> Task<Message> {
        // Rollback/Diff live inside the generations browser: close it
        // so the confirmation underneath stays visible.
        self.store.generations_browser = false;
        match self.parsed_generation() {
            Ok(generation) => self.request_store_action(StoreAction::Rollback(generation)),
            Err(error) => {
                self.store.error = Some(error);
                Task::none()
            }
        }
    }

    fn request_diff(&mut self) -> Task<Message> {
        self.store.generations_browser = false;
        match self.parsed_generation() {
            Ok(generation) => self.request_store_action(StoreAction::DiffClosures(generation)),
            Err(error) => {
                self.store.error = Some(error);
                Task::none()
            }
        }
    }

    fn request_prune(&mut self, dry_run: bool) -> Task<Message> {
        let keep = match self.store.keep_input.trim().parse::<u32>() {
            Ok(keep) if (1..=1000).contains(&keep) => keep,
            _ => {
                self.store.error = Some("Keep must be a number between 1 and 1000.".to_string());
                return Task::none();
            }
        };
        if dry_run {
            // A new preview replaces the generation its apply may rely on.
            self.store.prune_preview = None;
        } else if !self.store.prune_apply_matches_preview(keep) {
            self.store.error = Some("Preview this keep value before pruning.".into());
            return Task::none();
        }
        let expected_current = if dry_run {
            None
        } else {
            self.store
                .prune_preview
                .as_ref()
                .and_then(|preview| preview.current)
        };
        let expected_delete = if dry_run {
            None
        } else {
            self.store.prune_expected_delete()
        };
        self.request_store_action(StoreAction::PruneGenerations {
            keep,
            dry_run,
            expected_current,
            expected_delete,
        })
    }

    fn request_wipe(&mut self, dry_run: bool) -> Task<Message> {
        let age = self.store.history_age.trim().to_string();
        if age.is_empty() {
            self.store.error = Some("Enter an age like 30d.".to_string());
            return Task::none();
        }
        self.request_store_action(StoreAction::WipeHistory {
            older_than: Some(age),
            dry_run,
        })
    }

    /// Drop a dead session and return to login with an actionable message.
    fn handle_session_error(&mut self, error: &ApiError) -> bool {
        if error.code != ErrorCode::Unauthorized {
            return false;
        }
        self.sign_out();
        self.login.error = Some("Session expired. Sign in again.".to_string());
        true
    }

    fn sign_out(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.session = None;
        self.job = None;
        self.home = HomeState::default();
        self.settings = SettingsState::default();
        self.store = StoreState::default();
        self.users = UsersState::default();
        self.niri = NiriState::default();
        self.packages = PackagesState::default();
        self.printers = PrintersState::default();
        self.scanners = ScannersState::default();
        self.firewall = FirewallState::default();
        self.services = ServicesState::default();
        self.disks = DisksState::default();
        self.bluetooth = BluetoothState::default();
        self.network = NetworkState::default();
        self.theming = ThemingState::default();
        self.logs = LogsState::default();
        self.crontab = CrontabState::default();
        self.booster = BoosterState::default();
        self.apparmor = ApparmorState::default();
        self.tracee = TraceeState::default();
        self.fail2ban = Fail2banState::default();
        self.lynis = LynisState::default();
        self.screen = Screen::Home;
        self.login.password.clear();
        self.login.error = None;
    }
}

fn niri_key_message(
    event: iced::Event,
    _status: iced::event::Status,
    _window: window::Id,
) -> Option<Message> {
    let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) = event
    else {
        return None;
    };
    let key = key.as_ref();
    niri_combo(modifiers, &key).map(Message::NiriKeyCaptured)
}

fn niri_combo(
    modifiers: iced::keyboard::Modifiers,
    key: &iced::keyboard::Key<&str>,
) -> Option<String> {
    use iced::keyboard::key::Named;
    let key = match key {
        iced::keyboard::Key::Character(character) => character.to_uppercase(),
        iced::keyboard::Key::Named(named) => match named {
            Named::Control | Named::Shift | Named::Alt | Named::Super | Named::Meta => return None,
            other => format!("{other:?}"),
        },
        iced::keyboard::Key::Unidentified => return None,
    };
    let mut combo = Vec::new();
    if modifiers.logo() {
        combo.push("Mod".to_string());
    }
    if modifiers.control() {
        combo.push("Ctrl".to_string());
    }
    if modifiers.alt() {
        combo.push("Alt".to_string());
    }
    if modifiers.shift() {
        combo.push("Shift".to_string());
    }
    combo.push(key);
    Some(combo.join("+"))
}

/// Turn a daemon error into something a human can act on.
fn update_output_position(niri: &mut NiriState, index: usize) {
    let x = niri
        .output_position_x
        .get(index)
        .and_then(|value| value.parse().ok());
    let y = niri
        .output_position_y
        .get(index)
        .and_then(|value| value.parse().ok());
    if let Some(output) = niri.outputs.get_mut(index) {
        output.position = x.zip(y).map(|(x, y)| ursine_api::NiriPosition { x, y });
    }
}

/// Terminal-style output box for a tracked job. Close appears only after the
/// job completes (or the poll chain was lost): progress is exact terminal
/// text, never a percentage.
fn job_panel(job: &JobView) -> Element<'_, Message> {
    let title = if job.detached {
        format!("{} — connection lost", job.label)
    } else {
        App::job_summary(job)
    };
    let mut items: Vec<Element<'_, Message>> = vec![text(title).into()];
    if job.status == JobStatus::Running && !job.detached {
        items.push(text("Live output — Close appears when the job finishes.").into());
    }
    if job.detached {
        items.push(
            text("Lost connection to job output; the daemon may still be running it.").into(),
        );
    }
    // Shape only a tail: the full log reaches 1 MiB and would stall layout.
    let mut start = job.buffer.len().saturating_sub(JOB_PANEL_TAIL_BYTES);
    while start < job.buffer.len() && !job.buffer.is_char_boundary(start) {
        start += 1;
    }
    let shown = job.buffer.get(start..).unwrap_or_default();
    let body = if job.buffer.is_empty() {
        crate::widgets::text::monotext("waiting for output…")
    } else if start > 0 {
        crate::widgets::text::monotext(format!("… (earlier output not shown)\n{shown}"))
    } else {
        crate::widgets::text::monotext(shown)
    };
    items.push(
        container(
            scrollable(container(body).padding(8))
                .height(Length::Fixed(220.0))
                .id(iced::widget::Id::new(JOB_SCROLL_ID)),
        )
        .style(theme::content_card)
        .padding(4)
        .into(),
    );
    if !job.buffer.is_empty() {
        items.push(
            row(vec![button::text("Copy output")
                .on_press(Message::CopyJobOutput)
                .into()])
            .spacing(8)
            .into(),
        );
    }
    if job.truncated {
        items.push(text("Output truncated at the 1 MiB job log limit.").into());
    }
    if let Some(failure) = job.failure {
        items.push(text(failure_sentence(failure)).into());
    }
    if job.status == JobStatus::Done || job.detached {
        items.push(
            row(vec![button::suggested("Close")
                .on_press(Message::JobClose)
                .into()])
            .spacing(8)
            .into(),
        );
    }
    column(items).spacing(8).into()
}

/// The plain sentence shown under a failed job's output, one per reason.
fn failure_sentence(failure: JobFailure) -> &'static str {
    match failure {
        JobFailure::NotFound => "Failed: the package does not exist.",
        JobFailure::Unfree => {
            "Failed: the package has an unfree license and this machine does not allow it."
        }
        JobFailure::Network => "Failed: the network or a download failed. Try again later.",
        JobFailure::DiskFull => "Failed: the disk is full.",
        JobFailure::Other => "Failed: read the output above for the cause.",
    }
}

/// Render a failed `niri validate` response: one line per structured
/// field-level error from the daemon, raw niri stderr as the fallback.
/// Structured output only wins when at least one entry carries a location —
/// message-only entries (narrated miette, spanless wrappers) would otherwise
/// hide detail the raw stderr still has.
fn niri_validate_detail(value: &serde_json::Value) -> String {
    if let Some(list) = value.get("errors").and_then(serde_json::Value::as_array) {
        let located = list.iter().any(|entry| {
            entry
                .get("line")
                .and_then(serde_json::Value::as_u64)
                .is_some()
        });
        let lines: Vec<String> = list
            .iter()
            .filter_map(|entry| {
                let message = entry.get("message")?.as_str()?.to_string();
                let mut parts = Vec::new();
                if let Some(line) = entry.get("line").and_then(serde_json::Value::as_u64) {
                    parts.push(format!("line {line}"));
                }
                match (
                    entry.get("section").and_then(serde_json::Value::as_str),
                    entry.get("field").and_then(serde_json::Value::as_str),
                ) {
                    (Some(section), Some(field)) => parts.push(format!("{section} · {field}")),
                    (Some(section), None) => parts.push(section.to_string()),
                    _ => {}
                }
                if parts.is_empty() {
                    Some(message)
                } else {
                    Some(format!("{}: {}", parts.join(", "), message))
                }
            })
            .collect();
        if located && !lines.is_empty() {
            return lines.join("\n");
        }
    }
    let raw = value
        .get("stderr")
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .or_else(|| value.get("stdout").and_then(serde_json::Value::as_str))
        .unwrap_or("niri rejected the configuration");
    raw.trim().to_string()
}

/// Server state and saved settings in one call, for the Login protection view.
async fn fail2ban_snapshot(
    token: SessionToken,
) -> Result<(ursine_api::Fail2banStatus, ursine_api::Fail2banSettings), ApiError> {
    let status = client::fail2ban_status(token.clone()).await?;
    let settings = client::fail2ban_settings(token).await?;
    Ok((status, settings))
}

fn friendly(error: &ApiError) -> String {
    match error.code {
        ErrorCode::Unauthorized => "Invalid user name or password.".to_string(),
        ErrorCode::Forbidden => {
            "This account may not administer the system (wheel group required).".to_string()
        }
        ErrorCode::RateLimited => "Too many attempts. Wait a minute, then try again.".to_string(),
        _ => error.fix.as_ref().map_or_else(
            || error.message.clone(),
            |fix| format!("{} ({fix})", error.message),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_reason_has_a_plain_sentence() {
        assert_eq!(
            failure_sentence(JobFailure::NotFound),
            "Failed: the package does not exist."
        );
        assert_eq!(
            failure_sentence(JobFailure::Unfree),
            "Failed: the package has an unfree license and this machine does not allow it."
        );
        assert!(failure_sentence(JobFailure::Network).starts_with("Failed:"));
        assert!(failure_sentence(JobFailure::DiskFull).starts_with("Failed:"));
        assert!(failure_sentence(JobFailure::Other).starts_with("Failed:"));
    }

    #[test]
    fn width_classes_cover_the_breakpoints() {
        assert_eq!(ui::layout_mode_for_width(1080.0), LayoutMode::Wide);
        assert_eq!(ui::layout_mode_for_width(900.0), LayoutMode::Wide);
        assert_eq!(ui::layout_mode_for_width(899.0), LayoutMode::Compact);
        assert_eq!(ui::layout_mode_for_width(760.0), LayoutMode::Compact);
        assert_eq!(ui::layout_mode_for_width(759.0), LayoutMode::Narrow);
        assert_eq!(ui::layout_mode_for_width(640.0), LayoutMode::Narrow);
    }

    #[test]
    fn window_settings_follow_appearance_and_minimums() {
        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: None,
            buttons: iced_headerbar::WindowButtonLayout::default(),
            theme_name: None,
            font_name: None,
        };
        let main = main_window_settings(&appearance);
        assert_eq!(main.size, Size::new(1080.0, 720.0));
        assert_eq!(main.min_size, Some(Size::new(640.0, 480.0)));
        assert!(!main.decorations);
        assert!(main.transparent);
        assert!(!main.exit_on_close_request);
        assert!(main.closeable);
        assert!(main.minimizable);

        let minimal = Gtk4Appearance {
            buttons: iced_headerbar::WindowButtonLayout {
                left: Vec::new(),
                right: vec![WindowButton::Close],
            },
            ..appearance.clone()
        };
        let main = main_window_settings(&minimal);
        assert!(main.closeable);
        assert!(!main.minimizable);

        let child = child_window_settings(&appearance, (520.0, 360.0));
        assert_eq!(child.size, Size::new(520.0, 360.0));
        assert_eq!(child.min_size, Some(Size::new(260.0, 160.0)));
        assert!(!child.decorations);
        assert!(child.transparent);

        #[cfg(target_os = "linux")]
        {
            assert_eq!(
                main_window_settings(&appearance)
                    .platform_specific
                    .application_id,
                "org.feralos.Ursine"
            );
            assert_eq!(child.platform_specific.application_id, "org.feralos.Ursine");
        }
    }

    #[test]
    fn desktop_entry_matches_window_application_id_and_icon() {
        let entry = include_str!("../../../packaging/org.feralos.Ursine.desktop");
        assert!(entry.contains("Icon=org.feralos.Ursine"));
        assert!(entry.contains("StartupWMClass=org.feralos.Ursine"));
        assert!(entry.contains("Exec=ursine"));
        assert!(Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packaging/icons/org.feralos.Ursine.svg")
            .is_file());
    }

    #[test]
    fn main_window_resize_message_updates_layout_mode() {
        let (mut app, _task) = App::new();
        let main = app.main_window.expect("main window");
        let _ = app.handle_message(Message::WindowResized(main, Size::new(840.0, 600.0)));
        assert_eq!(app.main_window_width, 840.0);
        assert_eq!(app.layout_mode(), LayoutMode::Compact);
        let _ = app.handle_message(Message::WindowResized(main, Size::new(700.0, 500.0)));
        assert_eq!(app.main_window_width, 700.0);
        assert_eq!(app.layout_mode(), LayoutMode::Narrow);
        let _ = app.handle_message(Message::WindowResized(main, Size::new(1080.0, 720.0)));
        assert_eq!(app.layout_mode(), LayoutMode::Wide);
        ui::set_window_width(ui::MAIN_WINDOW_WIDTH);
    }

    #[test]
    fn views_build_in_every_layout_mode_and_child_resize_is_isolated() {
        let (mut app, _task) = App::new();
        let main = app.main_window.expect("main window");
        for (width, mode) in [
            (1080.0, LayoutMode::Wide),
            (840.0, LayoutMode::Compact),
            (700.0, LayoutMode::Narrow),
        ] {
            app.main_window_width = width;
            ui::set_window_width(width);
            assert_eq!(app.layout_mode(), mode);
            let _ = app.view(main);
        }
        let child = window::Id::unique();
        app.windows.insert(child, WindowKind::Confirm);
        app.window_maximized.insert(child, false);
        let _ = app.handle_message(Message::WindowResized(child, Size::new(300.0, 240.0)));
        assert_eq!(app.layout_mode(), LayoutMode::Narrow);
        assert_eq!(app.main_window_width, 700.0);
        assert_eq!(app.window_title(child), "Confirm");
        ui::set_window_width(ui::MAIN_WINDOW_WIDTH);
    }
}
