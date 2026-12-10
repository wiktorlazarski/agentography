use std::path::PathBuf;

use super::{App, Message, Scope, Target, install, recent_projects, view};
use iced::{
    Subscription, Task, event,
    keyboard::{self, key::Named},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChooserFocus {
    Close,
    ScopeChoice(Scope),
    GlobalTarget(Target),
    Cell(usize, Target),
    Remove(usize),
    Add,
    Cancel,
    Confirm,
}

pub(super) struct ProjectChooser {
    pub(super) projects: Vec<PathBuf>,
    pub(super) selected: Option<usize>,
    pub(super) target: Target,
    pub(super) scope: Scope,
    pub(super) picking: Option<u64>,
    pub(super) error: Option<String>,
    pub(super) focus: ChooserFocus,
}

impl ProjectChooser {
    pub(super) fn new(app: &App) -> Self {
        let projects = app.recent_projects.clone();
        let selected = app
            .project
            .as_ref()
            .and_then(|current| projects.iter().position(|p| p == current));
        let target = app.target;
        let focus = if app.scope == Scope::Global {
            ChooserFocus::GlobalTarget(target)
        } else if projects.is_empty() {
            ChooserFocus::Add
        } else {
            ChooserFocus::Cell(selected.unwrap_or(0), target)
        };
        Self {
            projects,
            selected,
            target,
            scope: app.scope,
            focus,
            picking: None,
            error: None,
        }
    }

    fn select(&mut self, row: usize, target: Target) {
        self.selected = Some(row);
        self.target = target;
        self.focus = ChooserFocus::Cell(row, target);
        self.error = None;
    }

    fn tab(&mut self, back: bool) {
        use ChooserFocus::*;
        let mut stops = vec![
            Close,
            ScopeChoice(Scope::Project),
            ScopeChoice(Scope::Global),
        ];
        if self.scope == Scope::Global {
            stops.push(GlobalTarget(self.target));
        } else {
            for row in 0..self.projects.len() {
                if row == self.selected.unwrap_or(0) {
                    stops.push(Cell(row, self.target));
                }
                stops.push(Remove(row));
            }
            stops.push(Add);
        }
        stops.push(Cancel);
        if self.scope == Scope::Global || self.selected.is_some() {
            stops.push(Confirm);
        }
        let current = stops
            .iter()
            .position(|&stop| stop == self.focus)
            .unwrap_or(0);
        let step = if back { stops.len() - 1 } else { 1 };
        self.focus = stops[(current + step) % stops.len()];
    }

    pub(super) fn reveal_focus(&self) -> Task<Message> {
        match self.focus {
            ChooserFocus::Cell(row, target) => view::reveal_project(row, target),
            ChooserFocus::Remove(row) => view::reveal_project(row, self.target),
            _ => Task::none(),
        }
    }
}

pub(super) fn shortcuts() -> Subscription<Message> {
    event::listen_with(|event, _, _| {
        let iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) = event
        else {
            return None;
        };
        match key.as_ref() {
            keyboard::Key::Character(" ")
                if !repeat && !modifiers.command() && !modifiers.alt() =>
            {
                Some(Message::ChooserKey(Named::Space))
            }
            keyboard::Key::Named(Named::Escape) => Some(Message::CancelChooser),
            keyboard::Key::Named(Named::Tab) => Some(Message::Tab(modifiers.shift())),
            keyboard::Key::Named(Named::Enter | Named::Space) if repeat => None,
            keyboard::Key::Named(
                key @ (Named::Enter
                | Named::Space
                | Named::ArrowLeft
                | Named::ArrowRight
                | Named::ArrowUp
                | Named::ArrowDown),
            ) if !modifiers.command() && !modifiers.alt() => Some(Message::ChooserKey(key)),
            _ => None,
        }
    })
}

impl App {
    pub(super) fn update_chooser(&mut self, message: Message) -> Task<Message> {
        let Some(chooser) = self.chooser.as_mut() else {
            return Task::none();
        };
        if let Message::Folder(request, path) = message {
            if chooser.picking == Some(request) {
                chooser.picking = None;
                if let Some(path) = path {
                    if !path.is_absolute() {
                        chooser.error = Some("Choose an absolute project folder.".into());
                        return Task::none();
                    }
                    recent_projects::remember(&mut chooser.projects, &path);
                    chooser.select(0, chooser.target);
                    return chooser.reveal_focus();
                }
            }
            return Task::none();
        }
        if chooser.picking.is_some() {
            return Task::none();
        }
        match message {
            Message::ChooseScope(scope) => {
                chooser.scope = scope;
                chooser.focus = ChooserFocus::ScopeChoice(scope);
                chooser.error = None;
                Task::none()
            }
            Message::GlobalTarget(target) if chooser.scope == Scope::Global => {
                chooser.target = target;
                chooser.focus = ChooserFocus::GlobalTarget(target);
                chooser.error = None;
                Task::none()
            }
            Message::AddProject if chooser.scope == Scope::Project => {
                self.folder_request += 1;
                let request = self.folder_request;
                chooser.picking = Some(request);
                chooser.focus = ChooserFocus::Add;
                chooser.error = None;
                let mut dialog = rfd::AsyncFileDialog::new().set_title("Add project folder");
                if let Some(folder) = chooser.selected.and_then(|i| chooser.projects.get(i)) {
                    dialog = dialog.set_directory(folder);
                }
                Task::perform(
                    async move { dialog.pick_folder().await.map(|p| p.path().to_owned()) },
                    move |p| Message::Folder(request, p),
                )
            }
            Message::SelectProject(row, target)
                if chooser.scope == Scope::Project && row < chooser.projects.len() =>
            {
                chooser.select(row, target);
                Task::none()
            }
            Message::RemoveRecentProject(path) if chooser.scope == Scope::Project => {
                let Some(row) = chooser.projects.iter().position(|project| project == &path) else {
                    return Task::none();
                };
                if self.recent_projects.contains(&path)
                    && let Some(directory) = &self.preferences_dir
                    && let Err(error) = recent_projects::remove(directory, &path)
                {
                    chooser.error = Some(format!(
                        "Could not remove the folder from recent projects. {error}"
                    ));
                    return Task::none();
                }
                self.recent_projects.retain(|project| project != &path);
                chooser.projects.remove(row);
                match chooser.selected {
                    Some(index) if index == row => chooser.selected = None,
                    Some(index) if index > row => chooser.selected = Some(index - 1),
                    _ => {}
                }
                chooser.focus = if chooser.projects.is_empty() {
                    ChooserFocus::Add
                } else {
                    ChooserFocus::Cell(chooser.selected.unwrap_or(0), chooser.target)
                };
                chooser.error = None;
                chooser.reveal_focus()
            }
            Message::CancelChooser | Message::Escape(_) => {
                self.chooser = None;
                Task::none()
            }
            Message::ConfirmProject => {
                let scope = chooser.scope;
                let target = chooser.target;
                let mut changed = self.scope != scope || self.target != target;
                match scope {
                    Scope::Project => {
                        let Some(path) = chooser
                            .selected
                            .and_then(|i| chooser.projects.get(i))
                            .cloned()
                        else {
                            return Task::none();
                        };
                        if !path.is_dir() {
                            chooser.error = Some("This folder is unavailable. Use Add project to choose an existing folder.".into());
                            return Task::none();
                        }
                        changed |= self.project.as_ref() != Some(&path);
                        recent_projects::remember(&mut self.recent_projects, &path);
                        if let Some(directory) = &self.preferences_dir
                            && let Err(error) = recent_projects::save(directory, &path)
                        {
                            eprintln!("Could not save recent project folders: {error}");
                        }
                        self.project = Some(path);
                    }
                    Scope::Global => {
                        let Some(&index) = self.results.get(self.selected) else {
                            return Task::none();
                        };
                        if install::global_root(target, self.catalog.entries[index].kind).is_err() {
                            return Task::none();
                        }
                    }
                }
                self.chooser = None;
                self.show_component = true;
                self.scope = scope;
                self.target = target;
                if changed {
                    self.invalidate();
                    return self.load_document();
                }
                Task::none()
            }
            Message::Tab(back) => {
                chooser.tab(back);
                chooser.reveal_focus()
            }
            Message::ChooserKey(key) => {
                use ChooserFocus::*;
                let action = match (chooser.focus, key) {
                    (Close | Cancel, Named::Enter | Named::Space) => Message::CancelChooser,
                    (ScopeChoice(scope), Named::Enter | Named::Space) => {
                        Message::ChooseScope(scope)
                    }
                    (ScopeChoice(_), Named::ArrowLeft) => Message::ChooseScope(Scope::Project),
                    (ScopeChoice(_), Named::ArrowRight) => Message::ChooseScope(Scope::Global),
                    (GlobalTarget(target), Named::Enter | Named::Space) => {
                        Message::GlobalTarget(target)
                    }
                    (GlobalTarget(_), Named::ArrowLeft) => Message::GlobalTarget(Target::Codex),
                    (GlobalTarget(_), Named::ArrowRight) => {
                        Message::GlobalTarget(Target::ClaudeCode)
                    }
                    (Add, Named::Enter | Named::Space) => Message::AddProject,
                    (Remove(row), Named::Enter | Named::Space) => {
                        Message::RemoveRecentProject(chooser.projects[row].clone())
                    }
                    (Confirm, Named::Enter | Named::Space) => Message::ConfirmProject,
                    (Cell(row, target), Named::Enter)
                        if chooser.selected == Some(row) && chooser.target == target =>
                    {
                        Message::ConfirmProject
                    }
                    (Cell(row, target), Named::Enter | Named::Space) => {
                        Message::SelectProject(row, target)
                    }
                    (Cell(row, target), direction) => {
                        let last = chooser.projects.len() - 1;
                        let (row, target) = match direction {
                            Named::ArrowUp => (row.saturating_sub(1), target),
                            Named::ArrowDown => ((row + 1).min(last), target),
                            Named::ArrowLeft => (row, Target::Codex),
                            Named::ArrowRight => (row, Target::ClaudeCode),
                            _ => return Task::none(),
                        };
                        chooser.select(row, target);
                        return chooser.reveal_focus();
                    }
                    _ => return Task::none(),
                };
                self.update_chooser(action)
            }
            _ => Task::none(),
        }
    }
}
