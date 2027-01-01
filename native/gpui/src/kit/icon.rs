//! Lucide icons, built into the app. Add one by copying its file from lucide-static into
//! `icons/` and naming it in the list below.
use gpui::{AssetSource, Hsla, Pixels, Result, SharedString, Styled, Svg, svg};
use std::borrow::Cow;

macro_rules! icons {
    ($($name:ident => $file:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon { $($name),* }
        impl Icon {
            pub const ALL: &[Icon] = &[$(Icon::$name),*];
            pub fn path(self) -> &'static str {
                match self { $(Icon::$name => concat!("icons/", $file, ".svg")),* }
            }
        }
        fn data(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/", $file, ".svg") =>
                    Some(include_bytes!(concat!("../../icons/", $file, ".svg"))),)*
                _ => None,
            }
        }
    };
}
icons! {
    AArrowDown => "a-arrow-down",
    AppWindow => "app-window",
    Archive => "archive",
    ArrowDown => "arrow-down",
    ArrowLeft => "arrow-left",
    ArrowRight => "arrow-right",
    ArrowUp => "arrow-up",
    ArrowUpRight => "arrow-up-right",
    AtSign => "at-sign",
    AudioLines => "audio-lines",
    BadgeCheck => "badge-check",
    Bell => "bell",
    Bluetooth => "bluetooth",
    Bold => "bold",
    Bookmark => "bookmark",
    BookmarkFilled => "bookmark-filled",
    Bot => "bot",
    Brain => "brain",
    Building2 => "building-2",
    Calculator => "calculator",
    Calendar => "calendar",
    CalendarPlus => "calendar-plus",
    Camera => "camera",
    ChartPie => "chart-pie",
    Check => "check",
    CheckCheck => "check-check",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    ChevronsLeft => "chevrons-left",
    ChevronsRight => "chevrons-right",
    ChevronsUpDown => "chevrons-up-down",
    Circle => "circle",
    CircleAlert => "circle-alert",
    CircleCheck => "circle-check",
    CircleDashed => "circle-dashed",
    CircleDot => "circle-dot",
    CircleHelp => "circle-help",
    CirclePlus => "circle-plus",
    CircleUser => "circle-user",
    CircleX => "circle-x",
    Clipboard => "clipboard",
    Clock => "clock",
    Clock2 => "clock-2",
    Cloud => "cloud",
    Code => "code",
    Columns3 => "columns-3",
    Command => "command",
    Copy => "copy",
    CornerDownLeft => "corner-down-left",
    CreditCard => "credit-card",
    Database => "database",
    Dot => "dot",
    Download => "download",
    Ellipsis => "ellipsis",
    EllipsisVertical => "ellipsis-vertical",
    ExternalLink => "external-link",
    Eye => "eye",
    EyeOff => "eye-off",
    File => "file",
    FileCode => "file-code",
    FileImage => "file-image",
    FileText => "file-text",
    FileUp => "file-up",
    Files => "files",
    FlaskConical => "flask-conical",
    Folder => "folder",
    FolderOpen => "folder-open",
    FolderPlus => "folder-plus",
    FolderSearch => "folder-search",
    Frame => "frame",
    GitBranch => "git-branch",
    GitCommitHorizontal => "git-commit-horizontal",
    Globe => "globe",
    GripHorizontal => "grip-horizontal",
    GripVertical => "grip-vertical",
    Hash => "hash",
    Heart => "heart",
    History => "history",
    House => "house",
    Image => "image",
    Inbox => "inbox",
    Info => "info",
    Italic => "italic",
    Key => "key",
    Keyboard => "keyboard",
    Languages => "languages",
    Layers => "layers",
    Layers2 => "layers-2",
    LayoutDashboard => "layout-dashboard",
    LayoutGrid => "layout-grid",
    LifeBuoy => "life-buoy",
    Link => "link",
    Link2 => "link-2",
    List => "list",
    ListChecks => "list-checks",
    ListFilter => "list-filter",
    ListTodo => "list-todo",
    Loader => "loader",
    LoaderCircle => "loader-circle",
    Lock => "lock",
    LogOut => "log-out",
    Mail => "mail",
    MailCheck => "mail-check",
    Map => "map",
    MapPin => "map-pin",
    Maximize => "maximize",
    Menu => "menu",
    MessageCircle => "message-circle",
    MessageCircleDashed => "message-circle-dashed",
    MessageSquare => "message-square",
    Mic => "mic",
    Minimize => "minimize",
    Minus => "minus",
    Monitor => "monitor",
    Moon => "moon",
    MoreHorizontal => "more-horizontal",
    MousePointer => "mouse-pointer",
    Move => "move",
    OctagonX => "octagon-x",
    Package => "package",
    Palette => "palette",
    PanelLeft => "panel-left",
    PanelLeftClose => "panel-left-close",
    PanelLeftOpen => "panel-left-open",
    PanelRight => "panel-right",
    Paperclip => "paperclip",
    Pause => "pause",
    Pencil => "pencil",
    Phone => "phone",
    Pin => "pin",
    Play => "play",
    Plus => "plus",
    Power => "power",
    Radio => "radio",
    Redo2 => "redo-2",
    RefreshCcw => "refresh-ccw",
    RefreshCw => "refresh-cw",
    Reply => "reply",
    RotateCcw => "rotate-ccw",
    RotateCw => "rotate-cw",
    Route => "route",
    Save => "save",
    Scissors => "scissors",
    Search => "search",
    SearchX => "search-x",
    Send => "send",
    Settings => "settings",
    Settings2 => "settings-2",
    Share => "share",
    Shield => "shield",
    ShieldAlert => "shield-alert",
    ShoppingCart => "shopping-cart",
    SlidersHorizontal => "sliders-horizontal",
    Smile => "smile",
    Sparkles => "sparkles",
    Square => "square",
    SquarePen => "square-pen",
    SquareStack => "square-stack",
    SquareTerminal => "square-terminal",
    Star => "star",
    Sun => "sun",
    Table => "table",
    Tag => "tag",
    Telescope => "telescope",
    Terminal => "terminal",
    TextCursor => "text-cursor",
    ThumbsDown => "thumbs-down",
    ThumbsUp => "thumbs-up",
    Trash => "trash",
    Trash2 => "trash-2",
    TrendingDown => "trending-down",
    TrendingUp => "trending-up",
    TriangleAlert => "triangle-alert",
    TriangleAlertFill => "triangle-alert-fill",
    Underline => "underline",
    Undo2 => "undo-2",
    Upload => "upload",
    User => "user",
    UserPlus => "user-plus",
    UserRoundX => "user-round-x",
    Users => "users",
    Volume2 => "volume-2",
    VolumeOff => "volume-off",
    Wallet => "wallet",
    WrapText => "wrap-text",
    X => "x",
    Zap => "zap",
    ZoomIn => "zoom-in",
    ZoomOut => "zoom-out",
}

impl Icon {
    /// Lucide strokes are 2 wide in a 24 box, so they shrink with the icon as on the web.
    pub fn draw(self, size: Pixels, color: Hsla) -> Svg {
        svg()
            .path(self.path())
            .size(size)
            .flex_none()
            .text_color(color)
    }
}

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(data(path).map(Cow::Borrowed))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let all = Icon::ALL.iter().map(|i| i.path());
        Ok(all
            .filter(|p| p.starts_with(path))
            .map(Into::into)
            .collect())
    }
}
