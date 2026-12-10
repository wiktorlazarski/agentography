mod appearance;
mod chooser;
mod document;
mod icons;
mod recent_projects;
mod style;
mod view;
mod zoom;

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
};

use crate::updates;
use agentography::{
    catalog::{Catalog, Kind, SearchIndex},
    install::{self, Plan, Target},
};
use appearance::Appearance;
pub(crate) use appearance::config_dir;
use chooser::{ChooserFocus, ProjectChooser};
use iced::{
    Size, Subscription, Task, event, keyboard, system, theme,
    widget::{Id, operation, selector},
    window,
};

const FILE_PAGE_SIZE: usize = 8;
const MIN_WINDOW_SIZE: Size = Size::new(640.0, 480.0);
const ALL_SOURCES: &str = "All sources";
const ALL_TYPES: &str = "All types";
const ALL_CATEGORIES: &str = "All categories";
const ALL_TOPICS: &str = "All topics";

fn settings() -> iced::Settings {
    iced::Settings {
        default_font: style::SANS,
        fonts: vec![
            (&include_bytes!("fonts/Inter.ttf")[..]).into(),
            (&include_bytes!("fonts/JetBrainsMono.ttf")[..]).into(),
        ],
        ..Default::default()
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(Catalog::bundled()?);
    iced::application(
        move || {
            let mut app = App::new(catalog.clone());
            app.preferences_dir = appearance::config_dir();
            if let Some(directory) = &app.preferences_dir {
                app.appearance = Appearance::load(directory);
                app.recent_projects = recent_projects::load(directory);
            }
            let task = Task::batch([
                updates::startup(app.preferences_dir.as_deref()).map(Message::AppUpdate),
                system::theme().map(Message::InitialTheme),
                app.load_document(),
            ]);
            (app, task)
        },
        App::update,
        App::themed_view,
    )
    .title("agentography")
    .settings(settings())
    .scale_factor(|app| f32::from(app.zoom_percent) / 100.0)
    .window(window::Settings {
        size: Size::new(1180.0, 790.0),
        min_size: Some(MIN_WINDOW_SIZE),
        position: window::Position::Centered,
        icon: Some(window::icon::from_rgba(
            include_bytes!("../../assets/window-icon-64.rgba").to_vec(),
            64,
            64,
        )?),
        // Show the window after the initial system appearance arrives to avoid a light flash.
        visible: false,
        exit_on_close_request: false,
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: "io.github.wiktorlazarski.engineering-agents-marketplace".into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .subscription(|app| {
        Subscription::batch([
            if app.chooser.is_some() {
                chooser::shortcuts()
            } else {
                event::listen_with(shortcut)
            },
            window::close_requests().map(Message::Close),
            system::theme_changes().map(Message::SystemTheme),
        ])
    })
    .run()?;
    Ok(())
}

struct App {
    catalog: Arc<Catalog>,
    appearance: Appearance,
    app_update: Option<updates::Status>,
    zoom_percent: u8,
    system_theme: theme::Mode,
    preferences_dir: Option<PathBuf>,
    search: SearchIndex,
    documents: document::Documents,
    show_sources: bool,
    source_names: Vec<String>,
    category_names: Vec<String>,
    topics_by_category: Vec<Vec<String>>,
    kinds: Vec<Kind>,
    kind_names: Vec<String>,
    kind_counts: HashMap<Kind, usize>,
    source: Option<usize>,
    category: Option<usize>,
    topic: Option<usize>,
    kind: Option<Kind>,
    query: String,
    results: Vec<usize>,
    first_catalog_row: usize,
    selected: usize,
    show_component: bool,
    target: Target,
    scope: Scope,
    project: Option<PathBuf>,
    recent_projects: Vec<PathBuf>,
    chooser: Option<ProjectChooser>,
    folder_request: u64,
    generation: u64,
    stage: Stage,
    notice: Option<String>,
    show_shortcuts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    Project,
    Global,
}

impl Scope {
    fn label(self) -> &'static str {
        match self {
            Self::Project => "Project",
            Self::Global => "Global",
        }
    }
}

enum Stage {
    Details,
    Previewing,
    Review {
        plan: Arc<Plan>,
        file: usize,
        content_page: usize,
    },
    Installing {
        close_after: Option<window::Id>,
    },
}

#[derive(Debug, Clone)]
enum Message {
    Appearance(Appearance),
    CycleAppearance,
    AppUpdate(updates::Status),
    DismissAppUpdate,
    Zoom(zoom::Action),
    InitialTheme(theme::Mode),
    SystemTheme(theme::Mode),
    Query(String),
    RetryDocument,
    DocumentLoaded(usize, document::Result),
    DocumentLink(String),
    Sources,
    Source(String),
    Category(String),
    Topic(String),
    Kind(String),
    Clear,
    CatalogScrolled(usize),
    OpenComponent(usize),
    OpenSelected,
    ShowCatalog,
    Move(isize),
    WindowResized,
    Target(Target),
    ChooseFolder,
    ChooseScope(Scope),
    GlobalTarget(Target),
    AddProject,
    SelectProject(usize, Target),
    RemoveRecentProject(PathBuf),
    CancelChooser,
    ConfirmProject,
    ChooserKey(keyboard::key::Named),
    Folder(u64, Option<PathBuf>),
    Preview,
    Previewed(u64, Result<Arc<Plan>, String>),
    SelectFile(usize),
    MovePart(isize),
    ScrollDetail(f32),
    Install,
    Installed(Result<usize, String>),
    Escape(event::Status),
    Back,
    OpenSource(SourceLink),
    LinkOpened(u64, Result<(), String>),
    SearchPressed,
    FocusSearch,
    Tab(bool),
    Shortcuts,
    Close(window::Id),
}

#[derive(Debug, Clone, Copy)]
enum SourceLink {
    Repository,
    Revision,
    Variant(usize),
}

fn shortcut(event: iced::Event, status: event::Status, _: window::Id) -> Option<Message> {
    if zoom::Action::from_event(&event).is_some() {
        return None;
    }
    if matches!(event, event::Event::Window(window::Event::Resized(_))) {
        return Some(Message::WindowResized);
    }
    let event::Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    }) = event
    else {
        return None;
    };
    use keyboard::key::Named;
    match key.as_ref() {
        keyboard::Key::Character("l" | "L")
            if modifiers.command() && modifiers.shift() && !repeat =>
        {
            Some(Message::CycleAppearance)
        }
        keyboard::Key::Character("f") if modifiers.command() => Some(Message::FocusSearch),
        keyboard::Key::Character("o") if modifiers.command() => Some(Message::ChooseFolder),
        keyboard::Key::Character("1") if modifiers.command() => {
            Some(Message::Target(Target::Codex))
        }
        keyboard::Key::Character("2") if modifiers.command() => {
            Some(Message::Target(Target::ClaudeCode))
        }
        keyboard::Key::Named(Named::Enter) if modifiers.command() && !repeat => {
            Some(if modifiers.shift() {
                Message::Install
            } else {
                Message::Preview
            })
        }
        keyboard::Key::Named(Named::Enter)
            if modifiers.is_empty() && !repeat && status == event::Status::Ignored =>
        {
            Some(Message::OpenSelected)
        }
        keyboard::Key::Named(Named::ArrowDown) if modifiers.alt() => Some(Message::Move(1)),
        keyboard::Key::Named(Named::ArrowUp) if modifiers.alt() => Some(Message::Move(-1)),
        keyboard::Key::Named(Named::ArrowRight) if modifiers.alt() => Some(Message::MovePart(1)),
        keyboard::Key::Named(Named::ArrowLeft) if modifiers.alt() => Some(Message::MovePart(-1)),
        keyboard::Key::Named(Named::PageDown) => Some(Message::ScrollDetail(320.0)),
        keyboard::Key::Named(Named::PageUp) => Some(Message::ScrollDetail(-320.0)),
        keyboard::Key::Named(Named::F1) if !repeat => Some(Message::Shortcuts),
        keyboard::Key::Named(Named::Tab) => Some(Message::Tab(modifiers.shift())),
        keyboard::Key::Named(Named::Escape) if !repeat => Some(Message::Escape(status)),
        _ => None,
    }
}

fn top(id: &'static str) -> Task<Message> {
    operation::snap_to(id, operation::RelativeOffset::START)
}

fn hidden_row_offset(list: &'static str, row: Id) -> impl selector::Selector<Output = f32> {
    let list_id = Id::from(list);
    let mut list_center = None;
    move |widget: selector::Candidate<'_>| {
        let bounds = widget.bounds();
        if widget.id() == Some(&list_id) {
            list_center = Some(bounds.center_y());
        }
        if widget.id() == Some(&row)
            && widget
                .visible_bounds()
                .is_none_or(|visible| visible.height < bounds.height)
        {
            Some(bounds.center_y() - list_center?)
        } else {
            None
        }
    }
}

fn reveal_row(list: &'static str, row: Id) -> Task<Message> {
    selector::find(hidden_row_offset(list, row)).then(move |offset| match offset {
        Some(y) => operation::scroll_to(list, operation::AbsoluteOffset { x: 0.0, y }),
        None => Task::none(),
    })
}

impl App {
    fn new(catalog: Arc<Catalog>) -> Self {
        let search = SearchIndex::new(&catalog);
        let source_names = std::iter::once(ALL_SOURCES.to_owned())
            .chain(catalog.sources.iter().map(|s| s.name.clone()))
            .collect();
        let mut kind_counts = HashMap::new();
        let mut categories = BTreeMap::new();
        for entry in &catalog.entries {
            *kind_counts.entry(entry.kind).or_default() += 1;
            let category = entry.discovery_category();
            let (_, topics) = categories
                .entry(category.to_lowercase())
                .or_insert_with(|| (category, BTreeMap::new()));
            if let Some(topic) = entry.discovery_topic() {
                topics.entry(topic.to_lowercase()).or_insert(topic);
            }
        }
        let mut category_names = vec![ALL_CATEGORIES.to_owned()];
        let mut topics_by_category = Vec::new();
        for (category, topics) in categories.into_values() {
            category_names.push(category.to_owned());
            topics_by_category.push(
                std::iter::once(ALL_TOPICS.to_owned())
                    .chain(topics.into_values().map(str::to_owned))
                    .collect(),
            );
        }
        let mut kinds: Vec<_> = kind_counts.keys().copied().collect();
        kinds.sort_by_key(ToString::to_string);
        let kind_names = std::iter::once(ALL_TYPES.to_owned())
            .chain(kinds.iter().map(ToString::to_string))
            .collect();
        let results = (0..catalog.entries.len()).collect();
        Self {
            catalog,
            appearance: Appearance::System,
            app_update: None,
            zoom_percent: 100,
            system_theme: theme::Mode::None,
            preferences_dir: None,
            search,
            documents: Default::default(),
            show_sources: false,
            source_names,
            category_names,
            topics_by_category,
            kinds,
            kind_names,
            kind_counts,
            results,
            first_catalog_row: 0,
            query: String::new(),
            selected: 0,
            show_component: false,
            kind: None,
            source: None,
            category: None,
            topic: None,
            target: Target::Codex,
            scope: Scope::Project,
            project: None,
            recent_projects: Vec::new(),
            chooser: None,
            folder_request: 0,
            generation: 0,
            stage: Stage::Details,
            notice: None,
            show_shortcuts: false,
        }
    }

    fn is_dark(&self) -> bool {
        match self.appearance {
            Appearance::System => self.system_theme == theme::Mode::Dark,
            Appearance::Light => false,
            Appearance::Dark => true,
        }
    }

    fn themed_view(&self) -> iced::Element<'_, Message> {
        // Keep the OS window in System mode so it continues reporting appearance changes.
        iced::widget::themer(Some(style::theme(self.is_dark())), self.view())
            .text_color(|theme| theme.palette().text)
            .background(|theme| theme.palette().background.into())
            .into()
    }

    fn invalidate(&mut self) {
        self.generation += 1;
        self.stage = Stage::Details;
        self.notice = None;
    }

    fn kind_count(&self, kind: Kind) -> usize {
        self.kind_counts.get(&kind).copied().unwrap_or_default()
    }

    fn refilter(&mut self, keep_selection: bool) -> Task<Message> {
        self.show_component = false;
        let previous = self.results.get(self.selected).copied();
        let source = self.source.map(|i| self.catalog.sources[i].id.as_str());
        let discovery = self.category.map(|i| {
            let topic = self
                .topic
                .map(|j| self.topics_by_category[i][j + 1].as_str());
            (self.category_names[i + 1].as_str(), topic)
        });
        self.results = self
            .search
            .search_in_discovery(&self.query, self.kind, source, discovery);
        self.selected = previous
            .filter(|_| keep_selection)
            .and_then(|id| self.results.iter().position(|&i| i == id))
            .unwrap_or(0);
        let reveal = if self.selected == 0 {
            self.first_catalog_row = 0;
            top("results")
        } else {
            self.reveal_selection()
        };
        if self.results.get(self.selected).copied() != previous {
            self.show_sources = false;
        } else if !matches!(self.stage, Stage::Previewing) {
            return reveal;
        }
        self.return_to_details(reveal)
    }

    fn return_to_details(&mut self, navigation: Task<Message>) -> Task<Message> {
        self.invalidate();
        Task::batch([navigation, top("detail"), self.load_document()])
    }

    fn load_document(&mut self) -> Task<Message> {
        if !matches!(self.stage, Stage::Details) {
            return Task::none();
        }
        self.results
            .get(self.selected)
            .map_or_else(Task::none, |&i| self.documents.request(&self.catalog, i))
    }

    fn select(&mut self, index: usize, keyboard: bool) -> Task<Message> {
        if index >= self.results.len() || index == self.selected {
            return Task::none();
        }
        self.invalidate();
        self.selected = index;
        self.show_sources = false;
        let scroll_results = if keyboard {
            self.reveal_selection()
        } else {
            Task::none()
        };
        Task::batch([top("detail"), scroll_results, self.load_document()])
    }

    fn reveal_selection(&self) -> Task<Message> {
        let list = match &self.stage {
            Stage::Review { plan, .. } if !plan.files().is_empty() => "paths",
            Stage::Review { .. } => return Task::none(),
            _ if !self.results.is_empty() => "results",
            _ => return Task::none(),
        };
        reveal_row(list, Id::from("selected-row"))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::AppUpdate(status) => {
                self.app_update = Some(status);
                return Task::none();
            }
            Message::DismissAppUpdate => {
                self.app_update = None;
                return Task::none();
            }
            Message::Zoom(action) => {
                self.zoom_percent = action.apply(self.zoom_percent);
                return Task::none();
            }
            Message::InitialTheme(mode) => {
                self.system_theme = mode;
                return window::latest()
                    .and_then(|id| window::set_mode(id, window::Mode::Windowed));
            }
            Message::SystemTheme(mode) => {
                self.system_theme = mode;
                return Task::none();
            }
            Message::CycleAppearance => {
                return self.update(Message::Appearance(match self.appearance {
                    Appearance::System => Appearance::Light,
                    Appearance::Light => Appearance::Dark,
                    Appearance::Dark => Appearance::System,
                }));
            }
            Message::Appearance(appearance) => {
                self.appearance = appearance;
                if let Some(directory) = &self.preferences_dir
                    && let Err(error) = appearance.save(directory)
                {
                    eprintln!("Could not save the appearance preference: {error}");
                }
                return Task::none();
            }
            _ => {}
        }
        // Keep the destination and receipt in view until the filesystem transaction finishes.
        if let Message::Close(id) = message {
            if let Stage::Installing { close_after } = &mut self.stage {
                *close_after = Some(id);
                return Task::none();
            }
            return window::close(id);
        }
        if let Message::DocumentLoaded(index, result) = message {
            self.documents
                .finish(index, self.results.get(self.selected).copied(), result);
            return self.load_document();
        }
        if self.chooser.is_some() {
            return self.update_chooser(message);
        }
        if matches!(self.stage, Stage::Installing { .. })
            && !matches!(message, Message::Installed(_))
        {
            return Task::none();
        }
        if matches!(self.stage, Stage::Review { .. })
            && matches!(
                message,
                Message::Query(_)
                    | Message::Source(_)
                    | Message::Category(_)
                    | Message::Topic(_)
                    | Message::Kind(_)
                    | Message::Clear
                    | Message::OpenComponent(_)
                    | Message::ShowCatalog
            )
        {
            return Task::none();
        }
        match message {
            Message::Query(query) => {
                self.query = query;
                return self.refilter(false);
            }
            Message::Source(name) => {
                self.source = self.catalog.sources.iter().position(|s| s.name == name);
                return self.refilter(true);
            }
            Message::Category(name) => {
                let category = self.category_names[1..]
                    .iter()
                    .position(|label| label == &name);
                if self.category != category {
                    self.category = category;
                    self.topic = None;
                }
                return self.refilter(true);
            }
            Message::Topic(name) => {
                self.topic = self.category.and_then(|i| {
                    self.topics_by_category[i][1..]
                        .iter()
                        .position(|label| label == &name)
                });
                return self.refilter(true);
            }
            Message::Kind(name) => {
                self.kind = self
                    .kinds
                    .iter()
                    .copied()
                    .find(|kind| kind.to_string() == name);
                return self.refilter(true);
            }
            Message::Clear => {
                self.query.clear();
                self.kind = None;
                self.source = None;
                self.category = None;
                self.topic = None;
                return self.refilter(false);
            }
            Message::CatalogScrolled(first) => self.first_catalog_row = first,
            Message::OpenComponent(index) if index < self.results.len() => {
                self.show_component = true;
                return self.select(index, false);
            }
            Message::OpenSelected
                if matches!(self.stage, Stage::Details) && !self.show_shortcuts =>
            {
                self.show_component = self.results.get(self.selected).is_some();
            }
            Message::SearchPressed if matches!(self.stage, Stage::Previewing) => {
                self.show_component = false;
                return self.return_to_details(Task::none());
            }
            Message::ShowCatalog | Message::FocusSearch => {
                self.show_component = false;
                let navigation = if matches!(message, Message::FocusSearch) {
                    Task::batch([top("results"), operation::focus("search")])
                } else {
                    self.reveal_selection()
                };
                if matches!(self.stage, Stage::Previewing | Stage::Review { .. }) {
                    return self.return_to_details(navigation);
                }
                return navigation;
            }
            Message::WindowResized => return self.reveal_selection(),
            Message::Move(offset) => {
                if let Stage::Review {
                    plan,
                    file,
                    content_page,
                } = &mut self.stage
                {
                    if !plan.files().is_empty() {
                        let next_file = file
                            .saturating_add_signed(offset)
                            .min(plan.files().len() - 1);
                        if next_file == *file {
                            return Task::none();
                        }
                        *file = next_file;
                        *content_page = 0;
                        return Task::batch([self.reveal_selection(), top("detail")]);
                    }
                } else {
                    return self.select(self.selected.saturating_add_signed(offset), true);
                }
            }
            Message::ScrollDetail(y) => {
                return operation::scroll_by("detail", operation::AbsoluteOffset { x: 0.0, y });
            }
            Message::Target(target) if target != self.target => {
                self.invalidate();
                self.target = target;
                return self.load_document();
            }
            Message::ChooseFolder if self.results.get(self.selected).is_some() => {
                if matches!(self.stage, Stage::Previewing) {
                    self.invalidate();
                }
                let chooser = ProjectChooser::new(self);
                let reveal = chooser.reveal_focus();
                self.chooser = Some(chooser);
                return reveal;
            }
            Message::Preview if matches!(self.stage, Stage::Details) => {
                let Some(&index) = self.results.get(self.selected) else {
                    return Task::none();
                };
                let project = match self.scope {
                    Scope::Project => {
                        let Some(path) = self.project.clone() else {
                            return Task::none();
                        };
                        Some(path)
                    }
                    Scope::Global => None,
                };
                self.invalidate();
                self.show_component = true;
                self.stage = Stage::Previewing;
                let (catalog, target, generation) =
                    (self.catalog.clone(), self.target, self.generation);
                return Task::perform(
                    async move {
                        let entry = &catalog.entries[index];
                        match project {
                            Some(path) => install::preview(&catalog, entry, &path, target),
                            None => install::preview_global(&catalog, entry, target),
                        }
                        .map(Arc::new)
                        .map_err(|e| e.to_string())
                    },
                    move |p| Message::Previewed(generation, p),
                );
            }
            Message::Previewed(generation, result)
                if generation == self.generation && matches!(self.stage, Stage::Previewing) =>
            {
                match result {
                    Ok(plan) => {
                        self.stage = Stage::Review {
                            plan,
                            file: 0,
                            content_page: 0,
                        }
                    }
                    Err(error) => {
                        self.stage = Stage::Details;
                        self.notice = Some(format!("Preview failed. {error}"));
                    }
                }
                return Task::batch([top("detail"), self.load_document()]);
            }
            Message::SelectFile(index) => {
                if let Stage::Review {
                    plan,
                    file,
                    content_page,
                } = &mut self.stage
                    && index < plan.files().len()
                {
                    let page_changed = *file / FILE_PAGE_SIZE != index / FILE_PAGE_SIZE;
                    *file = index;
                    *content_page = 0;
                    if page_changed {
                        return Task::batch([top("paths"), top("detail")]);
                    }
                    return top("detail");
                }
            }
            Message::MovePart(offset) => {
                if let Stage::Review {
                    plan,
                    file,
                    content_page,
                } = &mut self.stage
                    && let Some(change) = plan.files().get(*file)
                {
                    let next_page = content_page
                        .saturating_add_signed(offset)
                        .min(view::part_count(change) - 1);
                    if next_page != *content_page {
                        *content_page = next_page;
                        return top("detail");
                    }
                }
            }
            Message::Install => {
                if let Stage::Review { plan, .. } = &self.stage
                    && plan.is_installable()
                {
                    let plan = plan.clone();
                    self.stage = Stage::Installing { close_after: None };
                    return Task::perform(
                        async move { install::apply(&plan).map_err(|e| e.to_string()) },
                        Message::Installed,
                    );
                }
            }
            Message::Installed(result) => {
                let Stage::Installing { close_after } = self.stage else {
                    return Task::none();
                };
                self.invalidate();
                self.notice = Some(match result {
                    Ok(count) => format!(
                        "Installation complete. {count} {} changed.",
                        if count == 1 { "file" } else { "files" }
                    ),
                    Err(error) => format!(
                        "Installation stopped. {error} Preview changes again before installing."
                    ),
                });
                return close_after.map_or_else(
                    || Task::batch([self.reveal_selection(), top("detail"), self.load_document()]),
                    window::close,
                );
            }
            Message::Escape(_) if self.show_shortcuts => self.show_shortcuts = false,
            Message::Escape(event::Status::Ignored) | Message::Back => {
                self.show_component =
                    matches!(self.stage, Stage::Review { .. } | Stage::Previewing);
                self.invalidate();
                return Task::batch([self.reveal_selection(), top("detail"), self.load_document()]);
            }
            Message::Sources => self.show_sources = !self.show_sources,
            Message::RetryDocument => {
                if let Some(&i) = self.results.get(self.selected) {
                    self.documents.forget(i);
                }
                return self.load_document();
            }
            Message::DocumentLink(link) => {
                let base = self
                    .results
                    .get(self.selected)
                    .and_then(|i| self.documents.get(*i))
                    .and_then(|doc| doc.as_ref().ok()?.as_ref())
                    .map(|doc| doc.url.as_str());
                return self.open_link(&link, base);
            }
            Message::OpenSource(link) => {
                if let Some(entry) = self
                    .results
                    .get(self.selected)
                    .map(|i| &self.catalog.entries[*i])
                    && let Some(source) = self.catalog.source(&entry.source)
                {
                    let url = match link {
                        SourceLink::Repository => {
                            format!("https://github.com/{}", source.repository)
                        }
                        SourceLink::Revision => format!(
                            "https://github.com/{}/commit/{}",
                            source.repository, source.revision
                        ),
                        SourceLink::Variant(i) => {
                            let Some(variant) = entry.variants.get(i) else {
                                return Task::none();
                            };
                            source.entry_url(variant)
                        }
                    };
                    return self.open_link(&url, None);
                }
            }
            Message::LinkOpened(generation, Err(error)) if generation == self.generation => {
                self.notice = Some(format!("Could not open the upstream link. {error}"))
            }
            Message::Tab(true) => return operation::focus_previous(),
            Message::Tab(false) => return operation::focus_next(),
            Message::Shortcuts => self.show_shortcuts = !self.show_shortcuts,
            _ => {}
        }
        Task::none()
    }

    fn open_link(&self, link: &str, base: Option<&str>) -> Task<Message> {
        let Some(url) = document::web_link(link, base) else {
            return Task::done(Message::LinkOpened(
                self.generation,
                Err("Only HTTP and HTTPS links can be opened.".into()),
            ));
        };
        let generation = self.generation;
        Task::perform(
            async move { open::that_detached(url.as_str()).map_err(|e| e.to_string()) },
            move |result| Message::LinkOpened(generation, result),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentography::catalog::{Entry, Source};

    pub(super) fn catalog_app() -> App {
        let sources = ["first", "second"].map(|name| Source {
            id: name.into(),
            name: name.into(),
            repository: String::new(),
            revision: String::new(),
        });
        let web = Some(("Development", "Web"));
        let tools = Some(("Development", "Tools"));
        let design = Some(("Design", "Prototyping"));
        let entries = [
            ("Widget Pro", Kind::Agent, "first", web),
            ("Widget", Kind::Agent, "first", web),
            (
                "Widget Helper",
                Kind::Agent,
                "second",
                Some(("development", "web")),
            ),
            ("Designer", Kind::Agent, "first", design),
            ("Widget Skill", Kind::Skill, "first", tools),
            ("Unrelated", Kind::Agent, "first", None),
        ]
        .map(|(name, kind, source, discovery)| Entry {
            id: name.into(),
            name: name.into(),
            kind,
            category: "Engineering".into(),
            discovery_category: discovery.map(|(category, _)| category.into()),
            discovery_topic: discovery.map(|(_, topic)| topic.into()),
            source: source.into(),
            description: String::new(),
            variants: Vec::new(),
        });
        App::new(Arc::new(Catalog {
            sources: sources.into(),
            entries: entries.into(),
        }))
    }

    #[test]
    fn minimum_window_supports_search_selection_and_project_choice() -> Result<(), iced_test::Error>
    {
        use iced_test::{Simulator, selector::id};

        let mut app = catalog_app();
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        ui.click(id("search"))?;
        ui.typewrite("widget");
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.query, "widget");

        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        ui.find("4 results")?;
        ui.click("Widget Pro")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(
            app.catalog.entries[app.results[app.selected]].name,
            "Widget Pro"
        );

        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        let action = ui.click("Choose destination")?;
        assert!(
            action
                .bounds()
                .is_within(&iced::Rectangle::with_size(MIN_WINDOW_SIZE))
        );
        assert!(matches!(
            ui.into_messages().next(),
            Some(Message::ChooseFolder)
        ));
        Ok(())
    }

    #[test]
    fn two_pane_window_browses_category_and_topic_without_typing() -> Result<(), iced_test::Error> {
        use iced_test::{Simulator, selector::id, simulator::click};

        let size = Size::new(850.0, 560.0);
        let mut app = catalog_app();
        for (facet, option) in [("Category", 2), ("Topic", 1)] {
            let mut ui = Simulator::with_size(settings(), size, app.view());
            let bounds = ui.click(id(facet))?.bounds();
            // Iced paints menu options directly. Each menu row has the picker's height.
            let position = iced::Point::new(
                bounds.center_x(),
                bounds.y + bounds.height * (1.5 + option as f32),
            );
            ui.point_at(position);
            ui.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved {
                position,
            })]);
            ui.simulate(click());
            for message in ui.into_messages() {
                let _ = app.update(message);
            }
        }
        assert!(app.query.is_empty());
        assert_eq!(app.results, [4]);
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.find("1 result")?;
        ui.find("Development  /  Tools")?;
        assert!(
            ui.find("Choose destination")?
                .bounds()
                .is_within(&iced::Rectangle::with_size(size))
        );
        ui.click("Clear filters")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.results.len(), 6);
        assert!(
            Simulator::with_size(settings(), size, app.view())
                .find(id("Topic"))
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn update_progress_preserves_the_open_project_chooser() {
        let mut app = catalog_app();
        let selected = app.results[app.selected];
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::AppUpdate(updates::Status::Building));
        assert_eq!(app.app_update, Some(updates::Status::Building));
        assert!(app.chooser.is_some());
        let _ = app.update(Message::CancelChooser);
        let _ = app.update(Message::AppUpdate(updates::Status::Installed));
        let _ = app.update(Message::DismissAppUpdate);
        assert!(app.app_update.is_none());
        assert_eq!(app.results[app.selected], selected);
    }

    #[test]
    fn facets_keep_the_component_and_query_selects_the_best_match() {
        let mut app = catalog_app();
        assert_eq!(
            app.category_names,
            [ALL_CATEGORIES, "Design", "Development", "Engineering"]
        );

        let _ = app.update(Message::OpenComponent(1));
        let _ = app.update(Message::Sources);
        for filter in [
            Message::Category("Development".into()),
            Message::Topic("Web".into()),
            Message::Source("first".into()),
            Message::Kind(Kind::Agent.to_string()),
        ] {
            let _ = app.update(filter);
            assert_eq!(app.results[app.selected], 1);
            assert!(app.show_sources);
        }
        assert_eq!(app.results, [0, 1]);
        assert_eq!(app.kind_count(Kind::Agent), 5);
        assert_eq!(app.kind_count(Kind::Hook), 0);

        let _ = app.update(Message::OpenComponent(0));
        app.stage = Stage::Previewing;
        let generation = app.generation;
        let _ = app.update(Message::Query("widget".into()));
        assert_eq!(app.results, [1, 0]);
        assert_eq!(app.results[app.selected], 1);
        let _ = app.update(Message::Previewed(generation, Err("outdated".into())));
        assert!(matches!(app.stage, Stage::Details));
        assert!(app.notice.is_none());

        let _ = app.update(Message::Query("missing".into()));
        assert!(app.results.is_empty());
        let _ = app.update(Message::Move(1));
        let _ = app.update(Message::Clear);
        assert_eq!(app.results, [0, 1, 2, 3, 4, 5]);
        assert_eq!(app.selected, 0);
        assert_eq!(
            (app.category, app.topic, app.source, app.kind),
            (None, None, None, None)
        );
    }

    #[test]
    fn switching_categories_replaces_topics_and_browses_legacy_source_categories() {
        let mut app = catalog_app();
        let _ = app.update(Message::Category("Development".into()));
        assert_eq!(
            app.topics_by_category[app.category.unwrap()],
            [ALL_TOPICS, "Tools", "Web"]
        );
        let _ = app.update(Message::Topic("Web".into()));
        assert_eq!(app.results, [0, 1, 2]);
        app.stage = Stage::Previewing;
        let generation = app.generation;
        let _ = app.update(Message::Topic("Tools".into()));
        let _ = app.update(Message::Previewed(generation, Err("outdated".into())));
        assert_eq!(app.results, [4]);
        assert!(app.notice.is_none());
        assert!(matches!(app.stage, Stage::Details));
        let _ = app.update(Message::Category("Design".into()));
        assert_eq!(app.topic, None);
        assert_eq!(
            app.topics_by_category[app.category.unwrap()],
            [ALL_TOPICS, "Prototyping"]
        );
        assert_eq!(app.results, [3]);
        let _ = app.update(Message::Category("Engineering".into()));
        assert_eq!(app.topics_by_category[app.category.unwrap()], [ALL_TOPICS]);
        assert_eq!(app.results, [5]);
    }

    #[test]
    fn appearance_changes_preserve_search_and_the_reviewed_file() {
        let mut app = catalog_app();
        let _ = app.update(Message::Query("widget".into()));
        let _ = app.update(Message::Category("Development".into()));
        let _ = app.update(Message::Topic("Web".into()));
        let _ = app.update(Message::OpenComponent(1));
        let project = tempfile::tempdir().unwrap();
        let plan = Arc::new(
            install::preview(
                &app.catalog,
                &app.catalog.entries[app.results[app.selected]],
                project.path(),
                app.target,
            )
            .unwrap(),
        );
        app.stage = Stage::Review {
            plan: plan.clone(),
            file: 2,
            content_page: 1,
        };
        let filters = (app.category, app.topic, app.selected, app.generation);

        assert_eq!(app.appearance, Appearance::System);
        assert_eq!(
            app.update(Message::InitialTheme(theme::Mode::Dark)).units(),
            1
        );
        assert!(app.is_dark());
        let _ = app.update(Message::CycleAppearance);
        assert_eq!(app.appearance, Appearance::Light);
        assert!(!app.is_dark());
        let _ = app.update(Message::CycleAppearance);
        let _ = app.update(Message::SystemTheme(theme::Mode::Light));
        assert_eq!(app.appearance, Appearance::Dark);
        assert!(app.is_dark());
        let _ = app.update(Message::CycleAppearance);
        assert_eq!(app.appearance, Appearance::System);
        assert!(!app.is_dark());
        let _ = app.update(Message::SystemTheme(theme::Mode::Dark));
        assert!(app.is_dark());
        assert_eq!(app.query, "widget");
        assert_eq!(
            (app.category, app.topic, app.selected, app.generation),
            filters
        );
        assert!(matches!(&app.stage,
            Stage::Review {plan: reviewed, file: 2, content_page: 1}
                if Arc::ptr_eq(reviewed, &plan)
        ));
    }

    #[test]
    fn manual_appearance_reaches_the_open_menu_in_an_opposite_system_theme()
    -> Result<(), iced_test::Error> {
        use iced_test::{Simulator, selector::id};

        let mut app = catalog_app();
        let _ = app.update(Message::Appearance(Appearance::Dark));
        let temp = tempfile::tempdir().unwrap();
        let reference = temp.path().join("open-menu");
        let mut expected = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        expected.click(id("Category"))?;
        assert!(
            expected
                .snapshot(&style::theme(true))?
                .matches_hash(&reference)?
        );
        let mut actual = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.themed_view());
        assert!(
            !actual
                .snapshot(&iced::Theme::Light)?
                .matches_hash(&reference)?
        );
        actual.click(id("Category"))?;
        assert!(
            actual
                .snapshot(&iced::Theme::Light)?
                .matches_hash(&reference)?
        );
        Ok(())
    }

    #[test]
    fn escape_dismisses_help_before_leaving_the_review() {
        let mut app = catalog_app();
        let _ = app.update(Message::Category("Development".into()));
        let _ = app.update(Message::Topic("Web".into()));
        let reviewed_filters = (app.category, app.topic);
        let project = tempfile::tempdir().unwrap();
        let plan = Arc::new(
            install::preview(
                &app.catalog,
                &app.catalog.entries[0],
                project.path(),
                app.target,
            )
            .unwrap(),
        );
        app.stage = Stage::Review {
            plan: plan.clone(),
            file: 2,
            content_page: 1,
        };
        for status in [event::Status::Ignored, event::Status::Captured] {
            let _ = app.update(Message::Shortcuts);
            let _ = app.update(Message::Escape(status));
            assert!(!app.show_shortcuts);
            assert!(matches!(&app.stage,
                Stage::Review {plan: reviewed, file: 2, content_page: 1}
                    if Arc::ptr_eq(reviewed, &plan)
            ));
        }
        let _ = app.update(Message::Query("stale input".into()));
        assert!(app.query.is_empty());
        let _ = app.update(Message::Category("Design".into()));
        let _ = app.update(Message::Topic("Tools".into()));
        assert_eq!((app.category, app.topic), reviewed_filters);
        assert!(matches!(app.stage, Stage::Review { .. }));
        let _ = app.update(Message::Escape(event::Status::Ignored));
        assert!(matches!(app.stage, Stage::Details));
        app.stage = Stage::Review {
            plan,
            file: 0,
            content_page: 0,
        };
        let _ = app.update(Message::FocusSearch);
        assert!(matches!(app.stage, Stage::Details));
    }

    #[test]
    fn window_close_waits_for_install_completion() {
        let mut app = App::new(Arc::new(Catalog::bundled().unwrap()));
        let id = window::Id::unique();
        assert_eq!(app.update(Message::Close(id)).units(), 1);
        app.stage = Stage::Installing { close_after: None };
        assert_eq!(app.update(Message::Close(id)).units(), 0);
        let _ = app.update(Message::Back);
        assert!(
            matches!(app.stage, Stage::Installing { close_after: Some(pending) } if pending == id)
        );
        assert_eq!(app.update(Message::Installed(Ok(1))).units(), 1);
        assert!(matches!(app.stage, Stage::Details));
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|s| s.contains("1 file changed"))
        );
    }

    #[test]
    fn loading_documents_coalesces_selections_and_allows_retry() {
        let mut app = App::new(Arc::new(Catalog::bundled().unwrap()));
        assert_eq!(app.load_document().units(), 1);
        let first = app.results[0];
        let _ = app.update(Message::OpenComponent(1));
        let _ = app.update(Message::OpenComponent(2));
        let last = app.results[2];
        assert_eq!(app.documents.pending, Some(first));
        let _ = app.update(Message::DocumentLoaded(first, Err("stale".into())));
        assert!(app.documents.get(first).is_none());
        assert_eq!(app.documents.pending, Some(last));
        let _ = app.update(Message::DocumentLoaded(last, Err("offline".into())));
        assert_eq!(app.load_document().units(), 0);
        assert!(app.documents.get(last).is_some_and(|doc| doc.is_err()));
        assert_eq!(app.update(Message::RetryDocument).units(), 1);
        let _ = app.update(Message::DocumentLoaded(last, Ok(None)));
        assert!(matches!(app.documents.get(last), Some(Ok(None))));
        assert_eq!(app.load_document().units(), 0);
    }

    #[test]
    fn resizing_reveals_the_current_catalog_selection() {
        let mut app = App::new(Arc::new(Catalog::bundled().unwrap()));
        let _ = app.update(Message::OpenComponent(150));
        let entry = app.results[app.selected];
        let _ = app.update(Message::Kind(app.catalog.entries[entry].kind.to_string()));
        assert_eq!(app.results[app.selected], entry);
        let _ = app.update(Message::Kind(ALL_TYPES.into()));
        assert_eq!(app.update(Message::WindowResized).units(), 1);
        assert_eq!(app.selected, 150);
        app.results.clear();
        assert_eq!(app.update(Message::WindowResized).units(), 0);
    }

    #[test]
    fn short_catalog_scrolls_to_an_offscreen_selection_only() -> Result<(), iced_test::Error> {
        use iced::{Event, mouse};
        use iced_test::{Simulator, selector::id};

        let mut app = catalog_app();
        let _ = app.update(Message::Move(5));
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        let list = ui.find(id("results"))?.bounds();
        let selected = ui.find(id("selected-row"))?.bounds();
        let hidden = || hidden_row_offset("results", Id::from("selected-row"));
        assert_eq!(ui.find(hidden())?, selected.center_y() - list.center_y());
        ui.point_at(list.center());
        ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels {
                x: 0.0,
                y: -selected.y,
            },
        })]);
        assert!(ui.find(hidden()).is_err());
        Ok(())
    }

    #[test]
    fn enter_opens_the_selected_search_result_in_a_narrow_window() -> Result<(), iced_test::Error> {
        use iced_test::{Simulator, selector::id, simulator::press_key};

        let mut app = catalog_app();
        let _ = app.update(Message::Query("widget".into()));
        let _ = app.update(Message::Move(1));
        let selected = app.results[app.selected];
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        ui.click(id("search"))?;
        let enter = press_key(keyboard::key::Named::Enter, Some("\r".into()));
        let status = ui.simulate([enter.clone()])[0];
        drop(ui);
        let window = window::Id::unique();
        let _ = app.update(shortcut(enter.clone(), status, window).unwrap());
        assert!(app.show_component);
        assert_eq!(app.results[app.selected], selected);
        assert!(shortcut(enter.clone(), event::Status::Captured, window).is_none());
        let mut repeated = enter;
        if let iced::Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut repeated {
            *repeat = true;
        }
        assert!(shortcut(repeated, event::Status::Ignored, window).is_none());
        Ok(())
    }

    #[test]
    fn chooser_stages_a_project_and_target_until_confirmed() {
        let mut app = catalog_app();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("my-project");
        std::fs::create_dir(&path).unwrap();
        let prefs = temp.path().join("settings");
        app.preferences_dir = Some(prefs.clone());

        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::ConfirmProject);
        assert!(app.chooser.is_some());
        assert_eq!(app.project, None);
        let _ = app.update(Message::AddProject);
        let request = app.chooser.as_ref().unwrap().picking.unwrap();
        let _ = app.update(Message::Folder(request, Some(path.clone())));
        let _ = app.update(Message::SelectProject(0, Target::ClaudeCode));
        let _ = app.update(Message::CancelChooser);
        assert_eq!(app.project, None);
        assert_eq!(app.target, Target::Codex);
        assert!(recent_projects::load(&prefs).is_empty());

        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::AddProject);
        let next = app.chooser.as_ref().unwrap().picking.unwrap();
        let _ = app.update(Message::Folder(request, Some(temp.path().to_owned())));
        assert_eq!(app.chooser.as_ref().unwrap().picking, Some(next));
        let _ = app.update(Message::Folder(next, Some(path.clone())));
        let _ = app.update(Message::ChooserKey(keyboard::key::Named::ArrowRight));
        let _ = app.update(Message::ConfirmProject);
        assert!(app.chooser.is_none());
        assert_eq!(app.project.as_deref(), Some(path.as_path()));
        assert_eq!(app.target, Target::ClaudeCode);
        assert_eq!(recent_projects::load(&prefs), std::slice::from_ref(&path));
        assert!(matches!(app.stage, Stage::Details));
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0);

        std::fs::remove_dir(&path).unwrap();
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::ConfirmProject);
        assert!(app.chooser.as_ref().unwrap().error.is_some());
    }

    #[test]
    fn chooser_removes_history_immediately_and_keeps_the_confirmed_destination() {
        use keyboard::key::Named;
        let temp = tempfile::tempdir().unwrap();
        let active = temp.path().join("active");
        let other = temp.path().join("other");
        let prefs = temp.path().join("settings");
        for path in [&other, &active] {
            std::fs::create_dir(path).unwrap();
            std::fs::write(path.join("source"), b"keep").unwrap();
            recent_projects::save(&prefs, path).unwrap();
        }
        let mut app = catalog_app();
        app.preferences_dir = Some(prefs.clone());
        app.recent_projects = recent_projects::load(&prefs);
        app.project = Some(active.clone());
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::SelectProject(1, Target::ClaudeCode));
        let _ = app.update(Message::RemoveRecentProject(active.clone()));
        // A second queued press still refers to the same folder after the rows shift.
        let _ = app.update(Message::RemoveRecentProject(active.clone()));
        let chooser = app.chooser.as_ref().unwrap();
        assert_eq!(chooser.projects, std::slice::from_ref(&other));
        assert_eq!(chooser.selected, Some(0));
        assert_eq!(chooser.target, Target::ClaudeCode);
        assert_eq!(recent_projects::load(&prefs), std::slice::from_ref(&other));
        let _ = app.update(Message::CancelChooser);
        assert_eq!(app.project.as_ref(), Some(&active));
        assert_eq!(app.target, Target::Codex);

        let _ = app.update(Message::ChooseFolder);
        assert_eq!(app.chooser.as_ref().unwrap().selected, None);
        let _ = app.update(Message::SelectProject(0, Target::ClaudeCode));
        let _ = app.update(Message::Tab(false));
        assert_eq!(app.chooser.as_ref().unwrap().focus, ChooserFocus::Remove(0));
        let _ = app.update(Message::ChooserKey(Named::Space));
        let _ = app.update(Message::ConfirmProject);
        let chooser = app.chooser.as_ref().unwrap();
        assert!(chooser.projects.is_empty() && chooser.selected.is_none());
        assert_eq!(chooser.focus, ChooserFocus::Add);
        let _ = app.update(Message::CancelChooser);
        let _ = app.update(Message::ChooseFolder);
        assert_eq!(app.chooser.as_ref().unwrap().focus, ChooserFocus::Add);
        assert_eq!(app.project.as_ref(), Some(&active));
        assert!(recent_projects::load(&prefs).is_empty());
        for path in [&active, &other] {
            assert_eq!(std::fs::read(path.join("source")).unwrap(), b"keep");
        }
    }

    #[test]
    fn chooser_keeps_a_saved_row_on_write_failure_and_can_remove_a_newly_picked_row() {
        let mut app = catalog_app();
        let temp = tempfile::tempdir().unwrap();
        let saved = temp.path().join("saved");
        app.recent_projects.push(saved.clone());
        let invalid_prefs = temp.path().join("file");
        std::fs::write(&invalid_prefs, b"").unwrap();
        app.preferences_dir = Some(invalid_prefs);
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::RemoveRecentProject(saved.clone()));
        let chooser = app.chooser.as_ref().unwrap();
        assert!(chooser.error.is_some());
        assert_eq!(chooser.projects, std::slice::from_ref(&saved));
        assert_eq!(app.recent_projects, std::slice::from_ref(&saved));

        let _ = app.update(Message::AddProject);
        let request = app.chooser.as_ref().unwrap().picking.unwrap();
        let staged = temp.path().to_owned();
        let _ = app.update(Message::Folder(request, Some(staged.clone())));
        let _ = app.update(Message::RemoveRecentProject(staged));
        let chooser = app.chooser.as_ref().unwrap();
        assert_eq!(chooser.projects, [saved]);
        assert_eq!(chooser.selected, None);
        assert!(chooser.error.is_none());
    }

    #[test]
    fn cancelling_the_chooser_restores_an_active_review() {
        let mut app = catalog_app();
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_owned();
        app.project = Some(path.clone());
        app.recent_projects.push(path.clone());
        let plan = Arc::new(
            install::preview(&app.catalog, &app.catalog.entries[0], &path, app.target).unwrap(),
        );
        app.stage = Stage::Review {
            plan: plan.clone(),
            file: 0,
            content_page: 1,
        };
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::SelectProject(0, Target::ClaudeCode));
        for message in [
            Message::Query("other".into()),
            Message::Back,
            Message::Install,
            Message::Shortcuts,
        ] {
            let _ = app.update(message);
        }
        let _ = app.update(Message::AddProject);
        let request = app.chooser.as_ref().unwrap().picking.unwrap();
        let _ = app.update(Message::Folder(request, None));
        assert_eq!(app.chooser.as_ref().unwrap().selected, Some(0));
        let _ = app.update(Message::Escape(event::Status::Ignored));
        assert!(app.chooser.is_none());
        assert!(app.query.is_empty() && !app.show_shortcuts);
        assert_eq!(app.target, Target::Codex);
        assert!(
            matches!(&app.stage, Stage::Review {plan: reviewed, content_page:1,..} if Arc::ptr_eq(reviewed,&plan))
        );

        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::SelectProject(0, Target::ClaudeCode));
        let _ = app.update(Message::ConfirmProject);
        assert_eq!(app.target, Target::ClaudeCode);
        assert!(matches!(app.stage, Stage::Details));
    }

    #[test]
    fn global_choice_reviews_a_custom_root_without_a_project() -> Result<(), iced_test::Error> {
        use iced::futures::{StreamExt, executor::block_on};
        use iced_test::{
            Simulator,
            runtime::{Action, task},
        };
        const FIXTURE: &str = "AGENTOGRAPHY_UI_SCOPE_TEST_DIR";

        // Run with an isolated target configuration without changing the environment of other tests.
        let Some(directory) = std::env::var_os(FIXTURE) else {
            let temp = tempfile::tempdir().unwrap();
            let directory = temp.path().canonicalize().unwrap();
            let mut root = directory.join("custom-claude");
            while root.as_os_str().len() < 930 {
                root.push("nested-configuration-directory");
            }
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    std::thread::current().name().unwrap(),
                    "--nocapture",
                ])
                .env(FIXTURE, &directory)
                .env("CLAUDE_CONFIG_DIR", root)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}{}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(std::fs::read_dir(directory).unwrap().count(), 0);
            return Ok(());
        };
        let directory = PathBuf::from(directory);
        let root = PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR").unwrap());
        let size = MIN_WINDOW_SIZE / 1.5;
        let mut app = catalog_app();
        let _ = app.update(Message::ChooseFolder);
        assert_eq!(app.scope, Scope::Project);
        assert_eq!(app.chooser.as_ref().unwrap().focus, ChooserFocus::Add);
        for label in ["Global", "Claude Code"] {
            let mut ui = Simulator::with_size(settings(), size, app.view());
            ui.click(label)?;
            for message in ui.into_messages() {
                let _ = app.update(message);
            }
        }
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.find(root.display().to_string())?;
        ui.click("Use global")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.scope, Scope::Global);
        assert_eq!(app.project, None);
        assert_eq!(app.target, Target::ClaudeCode);
        assert!(app.recent_projects.is_empty());
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.find("Global")?;
        ui.find(root.display().to_string())?;
        ui.click("Review changes")?;
        let message = ui.into_messages().next().unwrap();
        let mut task = task::into_stream(app.update(message)).unwrap();
        let Some(Action::Output(result)) = block_on(task.next()) else {
            panic!("Missing preview result")
        };
        let _ = app.update(result);
        let Stage::Review { plan, .. } = &app.stage else {
            panic!("Expected a global review: {:?}", app.notice)
        };
        assert!(plan.is_global());
        assert_eq!(plan.destination_root(), root);
        assert!(!plan.is_installable());
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.find("Global · Claude Code")?;
        ui.find(root.display().to_string())?;
        drop(ui);
        // A short, two-pane window keeps its review body and footer outside the root's scroll area.
        let size = Size::new(768.0, 374.0);
        let window = iced::Rectangle::with_size(size);
        let mut ui = Simulator::with_size(settings(), size, app.view());
        let detail = ui.find(iced_test::selector::id("detail"))?.bounds();
        assert!(detail.height >= 80.0 && detail.is_within(&window));
        for label in [
            "Back to catalog",
            "Install changes",
            "Unavailable for this target",
        ] {
            let bounds = ui.find(label)?.bounds();
            assert!(bounds.height > 0.0 && bounds.is_within(&window), "{label}");
        }
        let path = ui.find(root.display().to_string())?;
        let viewport = path.visible_bounds().unwrap();
        let full_height = path.bounds().height;
        assert!(full_height > viewport.height);
        ui.point_at(viewport.center());
        let status = ui.simulate([iced::Event::Mouse(iced::mouse::Event::WheelScrolled {
            delta: iced::mouse::ScrollDelta::Pixels {
                x: 0.0,
                y: -full_height,
            },
        })]);
        assert_eq!(status, [event::Status::Captured]);
        drop(ui);
        assert_eq!(app.update(Message::Install).units(), 0);

        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::ChooseScope(Scope::Project));
        let _ = app.update(Message::Escape(event::Status::Ignored));
        assert_eq!(app.scope, Scope::Global);
        assert!(matches!(app.stage, Stage::Review { .. }));

        app.recent_projects.push(directory.clone());
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::ChooseScope(Scope::Project));
        let _ = app.update(Message::SelectProject(0, Target::Codex));
        let _ = app.update(Message::ConfirmProject);
        assert_eq!(app.scope, Scope::Project);
        assert_eq!(app.project.as_deref(), Some(directory.as_path()));
        assert_eq!(app.target, Target::Codex);
        assert!(matches!(app.stage, Stage::Details));
        Ok(())
    }

    #[test]
    fn changing_folder_supersedes_a_pending_preview() {
        let mut app = catalog_app();
        app.stage = Stage::Previewing;
        let previous = app.generation;
        let _ = app.update(Message::ChooseFolder);
        assert!(app.chooser.is_some());
        assert_ne!(app.generation, previous);
        let _ = app.update(Message::CancelChooser);
        let _ = app.update(Message::Previewed(previous, Err("late result".into())));
        assert!(matches!(app.stage, Stage::Details) && app.notice.is_none());
    }

    #[test]
    fn returning_to_the_catalog_discards_pending_preview_results() {
        let project = tempfile::tempdir().unwrap();
        for navigation in [
            Message::ShowCatalog,
            Message::FocusSearch,
            Message::Category("Development".into()),
        ] {
            let mut app = catalog_app();
            let _ = app.update(Message::Query("widget".into()));
            let _ = app.update(Message::OpenComponent(1));
            let selected = app.results[app.selected];
            app.project = Some(project.path().to_owned());
            let _ = app.update(Message::Preview);
            assert!(matches!(app.stage, Stage::Previewing));
            let request = app.generation;
            let plan = install::preview(
                &app.catalog,
                &app.catalog.entries[selected],
                project.path(),
                app.target,
            )
            .unwrap();

            let _ = app.update(navigation);
            assert_ne!(app.generation, request);
            for result in [Ok(Arc::new(plan)), Err("late failure".into())] {
                let _ = app.update(Message::Previewed(request, result));
                assert!(matches!(app.stage, Stage::Details));
                assert!(app.notice.is_none());
                assert!(!app.show_component);
                assert_eq!(app.update(Message::Install).units(), 0);
            }
            assert_eq!(app.query, "widget");
            assert_eq!(app.results[app.selected], selected);
            assert_eq!(app.project.as_deref(), Some(project.path()));
        }
    }

    #[test]
    fn pressing_or_editing_search_discards_the_pending_preview() -> Result<(), iced_test::Error> {
        use iced::{Event, mouse};
        use iced_test::{Simulator, selector::id};

        let project = tempfile::tempdir().unwrap();
        for edit in [false, true] {
            let mut app = catalog_app();
            let _ = app.update(Message::Query("widget".into()));
            let _ = app.update(Message::Sources);
            let selected = app.results[app.selected];
            app.project = Some(project.path().to_owned());
            let _ = app.update(Message::Preview);
            let request = app.generation;
            let plan = install::preview(
                &app.catalog,
                &app.catalog.entries[selected],
                project.path(),
                app.target,
            )
            .unwrap();

            if edit {
                let _ = app.update(Message::Query("widget ".into()));
            } else {
                let mut ui = Simulator::with_size(settings(), Size::new(1000.0, 700.0), app.view());
                let field = ui.find(id("search"))?.bounds();
                ui.point_at(field.center());
                ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left,
                ))]);
                for message in ui.into_messages() {
                    let _ = app.update(message);
                }
            }
            for result in [Ok(Arc::new(plan)), Err("late failure".into())] {
                let _ = app.update(Message::Previewed(request, result));
                assert!(matches!(app.stage, Stage::Details));
                assert!(app.notice.is_none());
            }
            assert_eq!(app.query, if edit { "widget " } else { "widget" });
            assert_eq!(app.generation, request + 1);
            assert_eq!(app.results[app.selected], selected);
            assert!(app.show_sources);
            assert!(!app.show_component);
        }
        Ok(())
    }

    #[test]
    fn search_clicks_and_drags_keep_the_native_caret_while_typing() -> Result<(), iced_test::Error>
    {
        use iced::{Event, Point, mouse};
        use iced_test::{Simulator, selector::id};

        for previewing in [false, true] {
            for drag in [false, true] {
                let mut app = catalog_app();
                let _ = app.update(Message::Query("widget".into()));
                if previewing {
                    app.stage = Stage::Previewing;
                }
                let mut ui = Simulator::with_size(settings(), Size::new(1000.0, 700.0), app.view());
                let field = ui.find(id("search"))?.bounds();
                ui.point_at(Point::new(field.x + 2.0, field.center_y()));
                ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left,
                ))]);
                if drag {
                    let position = field.center();
                    ui.point_at(position);
                    ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position })]);
                }
                ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
                    mouse::Button::Left,
                ))]);
                ui.typewrite("abc");
                for message in ui.into_messages() {
                    let _ = app.update(message);
                }
                assert_eq!(app.query, if drag { "abc" } else { "abcwidget" });
            }
        }
        Ok(())
    }

    #[test]
    fn switching_target_discards_in_flight_preview_and_back_keeps_filters() {
        let mut app = App::new(Arc::new(Catalog::bundled().unwrap()));
        let _ = app.update(Message::Query("Frontend Developer".into()));
        let _ = app.update(Message::Kind(Kind::Agent.to_string()));
        assert!(!app.results.is_empty());
        let project = tempfile::tempdir().unwrap();
        app.project = Some(project.path().to_owned());
        let _ = app.update(Message::Preview);
        assert!(matches!(app.stage, Stage::Previewing));
        let generation = app.generation;
        let _ = app.update(Message::Target(Target::ClaudeCode));
        let _ = app.update(Message::Previewed(generation, Err("Old preview".into())));
        assert!(matches!(app.stage, Stage::Details));
        assert!(app.notice.is_none());
        let _ = app.update(Message::Back);
        assert_eq!(app.query, "Frontend Developer");
        assert_eq!(app.kind, Some(Kind::Agent));
        assert_eq!(app.project.as_deref(), Some(project.path()));
    }
}
