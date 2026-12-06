mod style;
mod view;

use std::{collections::HashMap, path::PathBuf, sync::Arc};

use engineering_agents_marketplace::{
    catalog::{Catalog, Kind},
    install::{self, Plan, Target},
};
use iced::{Size, Subscription, Task, event, keyboard, widget::operation, window};

const PAGE_SIZE: usize = 12;
const ALL_SOURCES: &str = "All sources";
const ALL_TYPES: &str = "All types";

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Arc::new(Catalog::bundled()?);
    iced::application(move || App::new(catalog.clone()), App::update, App::view)
        .title("Engineering Agents Marketplace")
        .theme(style::theme())
        .font(&include_bytes!("fonts/DM-Sans.ttf")[..])
        .font(&include_bytes!("fonts/DM-Mono.ttf")[..])
        .default_font(style::SANS)
        .window(window::Settings {
            size: Size::new(1180.0, 790.0),
            min_size: Some(Size::new(850.0, 560.0)),
            position: window::Position::Centered,
            exit_on_close_request: false,
            ..Default::default()
        })
        .subscription(|_| {
            Subscription::batch([shortcuts(), window::close_requests().map(Message::Close)])
        })
        .run()?;
    Ok(())
}

struct App {
    catalog: Arc<Catalog>,
    by_id: HashMap<String, usize>,
    source_names: Vec<String>,
    kinds: Vec<Kind>,
    kind_names: Vec<String>,
    source: Option<usize>,
    kind: Option<Kind>,
    query: String,
    results: Vec<usize>,
    selected: usize,
    target: Target,
    project: Option<PathBuf>,
    generation: u64,
    stage: Stage,
    notice: Option<String>,
    show_shortcuts: bool,
}

enum Stage {
    Details,
    ChoosingFolder,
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
    Query(String),
    Source(String),
    Kind(String),
    Clear,
    Select(usize),
    Move(isize),
    Target(Target),
    ChooseFolder,
    Folder(u64, Option<PathBuf>),
    Preview,
    Previewed(u64, Result<Arc<Plan>, String>),
    SelectFile(usize),
    MovePart(isize),
    ScrollDetail(f32),
    Install,
    Installed(Result<usize, String>),
    Back,
    OpenSource(SourceLink),
    LinkOpened(u64, Result<(), String>),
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

fn shortcuts() -> Subscription<Message> {
    event::listen_with(|event, status, _| {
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
            keyboard::Key::Named(Named::ArrowDown) if modifiers.alt() => Some(Message::Move(1)),
            keyboard::Key::Named(Named::ArrowUp) if modifiers.alt() => Some(Message::Move(-1)),
            keyboard::Key::Named(Named::ArrowRight) if modifiers.alt() => {
                Some(Message::MovePart(1))
            }
            keyboard::Key::Named(Named::ArrowLeft) if modifiers.alt() => {
                Some(Message::MovePart(-1))
            }
            keyboard::Key::Named(Named::PageDown) => Some(Message::ScrollDetail(320.0)),
            keyboard::Key::Named(Named::PageUp) => Some(Message::ScrollDetail(-320.0)),
            keyboard::Key::Named(Named::F1) if !repeat => Some(Message::Shortcuts),
            keyboard::Key::Named(Named::Tab) => Some(Message::Tab(modifiers.shift())),
            keyboard::Key::Named(Named::Escape) if status == event::Status::Ignored => {
                Some(Message::Back)
            }
            _ => None,
        }
    })
}

fn top(id: &'static str) -> Task<Message> {
    operation::snap_to(id, operation::RelativeOffset::START)
}

fn reveal_row(id: &'static str, index: usize, count: usize) -> Task<Message> {
    let y = index as f32 / count.saturating_sub(1).max(1) as f32;
    operation::snap_to(id, operation::RelativeOffset { x: 0.0, y })
}

impl App {
    fn new(catalog: Arc<Catalog>) -> Self {
        let by_id = catalog
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.clone(), i))
            .collect();
        let source_names = std::iter::once(ALL_SOURCES.to_owned())
            .chain(catalog.sources.iter().map(|s| s.name.clone()))
            .collect();
        let mut kinds = Vec::new();
        for entry in &catalog.entries {
            if !kinds.contains(&entry.kind) {
                kinds.push(entry.kind);
            }
        }
        kinds.sort_by_key(ToString::to_string);
        let kind_names = std::iter::once(ALL_TYPES.to_owned())
            .chain(kinds.iter().map(ToString::to_string))
            .collect();
        let results = (0..catalog.entries.len()).collect();
        Self {
            catalog,
            by_id,
            source_names,
            kinds,
            kind_names,
            results,
            query: String::new(),
            selected: 0,
            kind: None,
            source: None,
            target: Target::Codex,
            project: None,
            generation: 0,
            stage: Stage::Details,
            notice: None,
            show_shortcuts: false,
        }
    }

    fn invalidate(&mut self) {
        self.generation += 1;
        self.stage = Stage::Details;
        self.notice = None;
    }

    fn refilter(&mut self) -> Task<Message> {
        self.invalidate();
        let source = self.source.map(|i| self.catalog.sources[i].id.as_str());
        self.results = self
            .catalog
            .search(&self.query, self.kind, source)
            .map(|entry| self.by_id[&entry.id])
            .collect();
        self.selected = 0;
        Task::batch([top("results"), top("detail")])
    }

    fn select(&mut self, index: usize) -> Task<Message> {
        if index >= self.results.len() || index == self.selected {
            return Task::none();
        }
        let page_changed = self.selected / PAGE_SIZE != index / PAGE_SIZE;
        self.invalidate();
        self.selected = index;
        if page_changed {
            Task::batch([top("results"), top("detail")])
        } else {
            top("detail")
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // Keep the destination and receipt in view until the filesystem transaction finishes.
        if let Message::Close(id) = message {
            if let Stage::Installing { close_after } = &mut self.stage {
                *close_after = Some(id);
                return Task::none();
            }
            return window::close(id);
        }
        if matches!(self.stage, Stage::Installing { .. })
            && !matches!(message, Message::Installed(_))
        {
            return Task::none();
        }
        match message {
            Message::Query(query) => {
                self.query = query;
                return self.refilter();
            }
            Message::Source(name) => {
                self.source = self.catalog.sources.iter().position(|s| s.name == name);
                return self.refilter();
            }
            Message::Kind(name) => {
                self.kind = self
                    .kinds
                    .iter()
                    .copied()
                    .find(|kind| kind.to_string() == name);
                return self.refilter();
            }
            Message::Clear => {
                self.query.clear();
                self.kind = None;
                self.source = None;
                return self.refilter();
            }
            Message::Select(index) => return self.select(index),
            Message::Move(offset) => {
                if let Stage::Review {
                    plan,
                    file,
                    content_page,
                } = &mut self.stage
                {
                    if !plan.files().is_empty() {
                        *file = file
                            .saturating_add_signed(offset)
                            .min(plan.files().len() - 1);
                        *content_page = 0;
                        return reveal_row("paths", *file, plan.files().len());
                    }
                } else {
                    let new = self.selected.saturating_add_signed(offset);
                    let select = self.select(new);
                    let start = self.selected / PAGE_SIZE * PAGE_SIZE;
                    let count = (self.results.len() - start).min(PAGE_SIZE);
                    return select.chain(reveal_row("results", self.selected - start, count));
                }
            }
            Message::ScrollDetail(y) => {
                return operation::scroll_by("detail", operation::AbsoluteOffset { x: 0.0, y });
            }
            Message::Target(target) if target != self.target => {
                self.invalidate();
                self.target = target;
            }
            Message::ChooseFolder if !matches!(self.stage, Stage::ChoosingFolder) => {
                self.invalidate();
                self.stage = Stage::ChoosingFolder;
                let generation = self.generation;
                let mut dialog = rfd::AsyncFileDialog::new().set_title("Choose project folder");
                if let Some(folder) = &self.project {
                    dialog = dialog.set_directory(folder);
                }
                return Task::perform(
                    async move { dialog.pick_folder().await.map(|f| f.path().to_owned()) },
                    move |p| Message::Folder(generation, p),
                );
            }
            Message::Folder(generation, folder)
                if generation == self.generation && matches!(self.stage, Stage::ChoosingFolder) =>
            {
                if let Some(folder) = folder {
                    self.project = Some(folder);
                }
                self.stage = Stage::Details;
            }
            Message::Preview if matches!(self.stage, Stage::Details) => {
                let (Some(project), Some(&index)) =
                    (self.project.clone(), self.results.get(self.selected))
                else {
                    return Task::none();
                };
                self.invalidate();
                self.stage = Stage::Previewing;
                let (catalog, target, generation) =
                    (self.catalog.clone(), self.target, self.generation);
                return Task::perform(
                    async move {
                        install::preview(&catalog, &catalog.entries[index], &project, target)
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
                return top("detail");
            }
            Message::SelectFile(index) => {
                if let Stage::Review {
                    plan,
                    file,
                    content_page,
                } = &mut self.stage
                    && index < plan.files().len()
                {
                    *file = index;
                    *content_page = 0;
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
                    *content_page = content_page
                        .saturating_add_signed(offset)
                        .min(view::part_count(change) - 1);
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
                return close_after.map_or_else(|| top("detail"), window::close);
            }
            Message::Back => {
                self.show_shortcuts = false;
                self.invalidate();
                return top("detail");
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
                    let generation = self.generation;
                    return Task::perform(
                        async move { open::that_detached(url).map_err(|e| e.to_string()) },
                        move |result| Message::LinkOpened(generation, result),
                    );
                }
            }
            Message::LinkOpened(generation, Err(error)) if generation == self.generation => {
                self.notice = Some(format!("Could not open the upstream link. {error}"))
            }
            Message::FocusSearch => return operation::focus("search"),
            Message::Tab(true) => return operation::focus_previous(),
            Message::Tab(false) => return operation::focus_next(),
            Message::Shortcuts => self.show_shortcuts = !self.show_shortcuts,
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
