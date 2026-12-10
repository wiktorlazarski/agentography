use super::*;
use crate::ui::{ChooserFocus, ProjectChooser, Scope, install};
use iced::{
    Length, Rectangle, Renderer, Size, Task, Theme,
    advanced::{
        Layout, Widget, layout, mouse, renderer,
        widget::{Tree, tree},
    },
    widget::{Id, column, tooltip},
};

const PROJECTS: &str = "chooser-projects";

fn cell_id(index: usize, target: Target) -> Id {
    Id::from(format!("project-{index}-{target}"))
}

pub(in crate::ui) fn reveal_project(index: usize, target: Target) -> Task<Message> {
    crate::ui::reveal_row(PROJECTS, cell_id(index, target))
}

impl ProjectChooser {
    pub(super) fn view<'a>(&'a self, component: Option<&'a Entry>, size: Size) -> View<'a> {
        let short = size.height < 540.0;
        let enabled = self.picking.is_none();
        let close = self.focus_ring(
            ChooserFocus::Close,
            button(Icon::Close.draw(16, secondary))
                .padding(8)
                .style(|theme, status| Tone::Quiet.button(theme, status))
                .on_press_maybe(enabled.then_some(Message::CancelChooser)),
        );
        let title = column![heading("Choose destination", 23)]
            .extend(component.map(|entry| {
                Text::new(prose(&entry.name))
                    .size(14)
                    .style(muted)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .into()
            }))
            .spacing(6)
            .width(Fill);
        let header = row![title, tooltip(close, "Close", tooltip::Position::Bottom)].spacing(12);
        let scopes = [Scope::Project, Scope::Global].into_iter().map(|scope| {
            self.focus_ring(
                ChooserFocus::ScopeChoice(scope),
                control(
                    scope.label(),
                    if scope == self.scope {
                        Tone::Selected
                    } else {
                        Tone::Outlined
                    },
                    enabled.then_some(Message::ChooseScope(scope)),
                ),
            )
        });
        let header =
            column![header, iced::widget::Row::with_children(scopes).spacing(4)].spacing(4);
        let add = self.focus_ring(
            ChooserFocus::Add,
            icon_control(
                if enabled {
                    "Add project…"
                } else {
                    "Choosing folder…"
                },
                Icon::AddFolder,
                if self.projects.is_empty() {
                    Tone::Primary
                } else {
                    Tone::Quiet
                },
                enabled.then_some(Message::AddProject),
            ),
        );
        let cancel = self.focus_ring(
            ChooserFocus::Cancel,
            control(
                "Cancel",
                Tone::Quiet,
                enabled.then_some(Message::CancelChooser),
            ),
        );
        let error = self
            .error
            .as_deref()
            .map(|message| text(message).size(13).width(Fill).into());
        let spacing = if short { 6 } else { 18 };
        let body = if self.scope == Scope::Global {
            let targets = Target::ALL.into_iter().map(|target| {
                self.focus_ring(
                    ChooserFocus::GlobalTarget(target),
                    control(
                        target.to_string(),
                        if target == self.target {
                            Tone::Selected
                        } else {
                            Tone::Outlined
                        },
                        Some(Message::GlobalTarget(target)),
                    ),
                )
            });
            let root = component.map(|entry| install::global_root(self.target, entry.kind));
            let confirm = self.focus_ring(
                ChooserFocus::Confirm,
                control(
                    "Use global",
                    Tone::Primary,
                    root.as_ref()
                        .is_some_and(Result::is_ok)
                        .then_some(Message::ConfirmProject),
                ),
            );
            let location = match root {
                Some(Ok(path)) => path.display().to_string(),
                Some(Err(error)) => error.to_string(),
                None => String::new(),
            };
            column![
                header,
                iced::widget::Row::with_children(targets).spacing(4),
                container(scroll_pane(mono(location)).height(iced::Shrink)).max_height(72),
                row![Space::new().width(Fill), cancel, confirm]
                    .align_y(Center)
                    .spacing(6)
            ]
        } else if self.projects.is_empty() {
            column![
                header,
                text("Add your first project folder below.")
                    .size(14)
                    .style(muted),
                row![add, Space::new().width(Fill), cancel].align_y(Center),
            ]
            .extend(error)
        } else {
            let target_width = if size.width < 560.0 { 76 } else { 104 };
            let table = self.project_table(short, target_width);
            let confirm = self.focus_ring(
                ChooserFocus::Confirm,
                control(
                    "Use project",
                    Tone::Primary,
                    (enabled && self.selected.is_some()).then_some(Message::ConfirmProject),
                ),
            );
            let actions = row![add, Space::new().width(Fill), cancel, confirm]
                .spacing(6)
                .align_y(Center);
            column![header, table, actions].extend(error)
        }
        .spacing(spacing);
        let panel = container(body)
            .padding(if short { 12 } else { 24 })
            .width(Fill)
            .max_width(760)
            .style(style::chooser_panel);
        container(panel)
            .padding(if short { 8 } else { 20 })
            .center(Fill)
            .style(style::chooser_scrim)
            .into()
    }

    fn project_table(&self, short: bool, target_width: u32) -> View<'_> {
        const REMOVE_WIDTH: u32 = 66;
        let headers = row![
            text("Folder")
                .size(12)
                .font(MEDIUM)
                .style(muted)
                .width(Fill),
            target_heading(Target::Codex, target_width),
            target_heading(Target::ClaudeCode, target_width),
            Space::new().width(REMOVE_WIDTH),
        ]
        .padding([9, 12])
        .align_y(Center);

        let mut rows = Column::new();
        for (index, path) in self.projects.iter().enumerate() {
            if index > 0 {
                rows = rows.push(divider());
            }
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let project = row![
                Icon::Folder.draw(16, secondary),
                column![heading(name, 14), mono(path.to_string_lossy()).style(muted)]
                    .spacing(3)
                    .width(Fill)
            ]
            .align_y(Center)
            .spacing(10)
            .width(Fill);
            let remove = control(
                "Remove",
                Tone::Quiet,
                self.picking
                    .is_none()
                    .then(|| Message::RemoveRecentProject(path.clone())),
            )
            .padding([7, 5]);
            let remove = tooltip(
                self.focus_ring(ChooserFocus::Remove(index), remove),
                text(format!("Remove {} from recent projects", path.display())),
                tooltip::Position::Top,
            );
            rows = rows.push(
                row![
                    project,
                    self.cell(index, Target::Codex, target_width),
                    self.cell(index, Target::ClaudeCode, target_width),
                    container(remove)
                        .center_x(REMOVE_WIDTH)
                        .id(Id::from(format!("remove-project-{index}")))
                ]
                .padding([5, 12])
                .align_y(Center),
            );
        }
        container(column![
            container(headers).width(Fill).style(style::rail),
            divider(),
            container(
                scroll_pane(rows)
                    .height(if short { Fill } else { iced::Shrink })
                    .id(PROJECTS)
            )
            .max_height(244),
        ])
        .width(Fill)
        .padding(1)
        .style(style::chooser_table)
        .into()
    }

    fn cell(&self, index: usize, target: Target, width: u32) -> View<'_> {
        let selected = self.selected == Some(index) && self.target == target;
        let dot = container(Space::new().width(8).height(8)).style(move |theme| {
            if selected {
                style::indicator(theme).border(iced::border::rounded(4))
            } else {
                container::Style::default()
            }
        });
        let radio = container(dot).center(17).style(style::chooser_radio);
        let button = button(container(radio).width(Fill).center_y(34).align_x(Center))
            .padding(0)
            .width(Fill)
            .on_press_maybe(
                self.picking
                    .is_none()
                    .then_some(Message::SelectProject(index, target)),
            )
            .style(|theme, status| Tone::Quiet.button(theme, status));
        container(self.focus_ring(ChooserFocus::Cell(index, target), button))
            .width(width)
            .id(cell_id(index, target))
            .into()
    }

    fn focus_ring<'a>(&self, item: ChooserFocus, button: Button<'a, Message>) -> View<'a> {
        let focused = self.focus == item && self.picking.is_none();
        container(button)
            .padding(3)
            .style(move |theme| {
                if focused {
                    style::chooser_focus(theme)
                } else {
                    container::Style::default()
                }
            })
            .into()
    }
}

fn target_heading(target: Target, width: u32) -> View<'static> {
    text(target.to_string())
        .size(12)
        .font(MEDIUM)
        .style(muted)
        .width(width)
        .align_x(Center)
        .into()
}

// Keep the catalog's widget tree and scroll positions, but expose only its drawing while modal.
pub(super) fn backdrop(view: View<'_>) -> View<'_> {
    Element::new(Backdrop(view))
}

struct Backdrop<'a>(View<'a>);

impl Widget<Message, Theme, Renderer> for Backdrop<'_> {
    fn tag(&self) -> tree::Tag {
        self.0.as_widget().tag()
    }
    fn state(&self) -> tree::State {
        self.0.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.0.as_widget().children()
    }
    fn diff(&self, tree: &mut Tree) {
        self.0.as_widget().diff(tree);
    }
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.0.as_widget_mut().layout(tree, renderer, limits)
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.0.as_widget().draw(
            tree,
            renderer,
            theme,
            style,
            layout,
            mouse::Cursor::Unavailable,
            viewport,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{MIN_WINDOW_SIZE, hidden_row_offset, settings, tests::catalog_app};
    use iced_test::{Simulator, selector::id, simulator::click};

    #[test]
    fn zoomed_minimum_window_keeps_modal_controls_reachable_and_background_inert()
    -> Result<(), iced_test::Error> {
        let size = MIN_WINDOW_SIZE / 1.5;
        let mut app = catalog_app();
        let background = Simulator::with_size(settings(), size, app.view())
            .find("Shortcuts")?
            .bounds();
        let _ = app.update(Message::ChooseFolder);
        assert_eq!(app.chooser.as_ref().unwrap().focus, ChooserFocus::Add);
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.find("Add your first project folder below.")?;
        for label in ["Folder", "Codex", "Claude Code", "Use project"] {
            assert!(ui.find(label).is_err(), "{label}");
        }
        ui.find("Cancel")?;
        assert!(ui.find("Shortcuts").is_err());
        ui.point_at(background.center());
        ui.simulate(click());
        ui.click("Add project…")?;
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::AddProject]
        ));

        let _ = app.update(Message::ChooserKey(iced::keyboard::key::Named::Enter));
        let picking = app.chooser.as_ref().unwrap().picking.unwrap();
        let _ = app.update(Message::Folder(picking, None));
        let _ = app.update(Message::Escape(iced::event::Status::Ignored));
        assert!(app.chooser.is_none());
        let projects = tempfile::tempdir().unwrap();
        app.recent_projects = (0..8)
            .map(|i| projects.path().join(i.to_string()).join("workspace"))
            .collect();
        app.recent_projects[3] = projects
            .path()
            .join("long-parent/".repeat(90))
            .join("workspace");
        let _ = app.update(Message::ChooseFolder);
        let _ = app.update(Message::SelectProject(1, Target::Codex));
        let mut ui = Simulator::with_size(settings(), size, app.view());
        let bounds = Rectangle::with_size(size);
        assert!(
            ui.find(hidden_row_offset(PROJECTS, cell_id(0, Target::Codex)))
                .is_err()
        );
        let last = ui.find(cell_id(7, Target::Codex))?.bounds();
        let list = ui.find(id(PROJECTS))?.bounds();
        assert_eq!(
            ui.find(hidden_row_offset(PROJECTS, cell_id(7, Target::Codex)))?,
            last.center_y() - list.center_y()
        );
        for label in [
            "Choose destination",
            "Project",
            "Global",
            "Folder",
            "Codex",
            "Claude Code",
            "Add project…",
            "Cancel",
            "Use project",
        ] {
            assert!(ui.find(label)?.bounds().is_within(&bounds), "{label}");
        }
        for target in Target::ALL {
            let cell = ui.click(id(format!("project-0-{target}")))?.bounds();
            assert!(
                (cell.center_x() - ui.find(target.to_string())?.bounds().center_x()).abs() < 1.0
            );
        }
        let remove = ui.click(id("remove-project-0"))?.bounds();
        assert!(remove.is_within(&bounds));
        ui.click("Use project")?;
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [
                Message::SelectProject(0, Target::Codex),
                Message::SelectProject(0, Target::ClaudeCode),
                Message::RemoveRecentProject(path),
                Message::ConfirmProject
            ] if path == &app.recent_projects[0]
        ));
        Ok(())
    }
}
