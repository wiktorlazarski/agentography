use super::*;
use crate::ui::{ChooserFocus, ProjectChooser};
use iced::{
    Length, Rectangle, Renderer, Size, Task, Theme,
    advanced::{
        Layout, Widget, layout, mouse, renderer,
        widget::{Tree, tree},
    },
    widget::{Id, column, operation, selector, tooltip},
};

const TARGET_WIDTH: u32 = 104;
const PROJECTS: &str = "chooser-projects";

fn cell_id(index: usize, target: Target) -> Id {
    Id::from(format!("project-{index}-{target}"))
}

pub(in crate::ui) fn reveal_project(index: usize, target: Target) -> Task<Message> {
    selector::find(hidden_cell_offset(index, target)).then(|offset| match offset {
        Some(y) => operation::scroll_to(PROJECTS, operation::AbsoluteOffset { x: 0.0, y }),
        None => Task::none(),
    })
}

fn hidden_cell_offset(index: usize, target: Target) -> impl selector::Selector<Output = f32> {
    let list_id = Id::from(PROJECTS);
    let cell = cell_id(index, target);
    let mut list_center = None;
    move |widget: selector::Candidate<'_>| {
        let bounds = widget.bounds();
        if widget.id() == Some(&list_id) {
            list_center = Some(bounds.center_y());
        }
        if widget.id() == Some(&cell)
            && widget
                .visible_bounds()
                .is_none_or(|v| v.height < bounds.height)
        {
            Some(bounds.center_y() - list_center?)
        } else {
            None
        }
    }
}

impl ProjectChooser {
    pub(super) fn view<'a>(&'a self, component: Option<&'a Entry>) -> View<'a> {
        let enabled = self.picking.is_none();
        let close = self.focus_ring(
            ChooserFocus::Close,
            button(Icon::Close.draw(16, secondary))
                .padding(8)
                .style(|theme, status| Tone::Quiet.button(theme, status))
                .on_press_maybe(enabled.then_some(Message::CancelChooser)),
        );
        let title = column![heading("Choose project", 23)]
            .extend(component.map(|entry| {
                text(format!(
                    "Select a project and target for {}.",
                    prose(&entry.name)
                ))
                .size(14)
                .style(muted)
                .wrapping(text::Wrapping::WordOrGlyph)
                .into()
            }))
            .spacing(6)
            .width(Fill);
        let header = row![title, tooltip(close, "Close", tooltip::Position::Bottom)].spacing(12);
        let headers = row![
            text("Project")
                .size(12)
                .font(MEDIUM)
                .style(muted)
                .width(Fill),
            target_heading(Target::Codex),
            target_heading(Target::ClaudeCode),
        ]
        .padding([9, 12])
        .align_y(Center);

        let mut rows = Column::new();
        if self.projects.is_empty() {
            rows = rows.push(
                container(
                    text("Add your first project folder below.")
                        .size(14)
                        .style(muted),
                )
                .width(Fill)
                .center_y(78)
                .padding([0, 12]),
            );
        }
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
            rows = rows.push(
                row![
                    project,
                    self.cell(index, Target::Codex),
                    self.cell(index, Target::ClaudeCode)
                ]
                .padding([5, 12])
                .align_y(Center),
            );
        }
        let table = container(column![
            container(headers).width(Fill).style(style::rail),
            divider(),
            container(scroll_pane(rows).height(iced::Shrink).id(PROJECTS)).max_height(244),
        ])
        .width(Fill)
        .padding(1)
        .style(style::chooser_table);

        let add = self.focus_ring(
            ChooserFocus::Add,
            icon_control(
                if enabled {
                    "Add project…"
                } else {
                    "Choosing folder…"
                },
                Icon::AddFolder,
                Tone::Quiet,
                enabled.then_some(Message::AddProject),
            ),
        );
        let actions = row![
            Space::new().width(Fill),
            self.focus_ring(
                ChooserFocus::Cancel,
                control(
                    "Cancel",
                    Tone::Quiet,
                    enabled.then_some(Message::CancelChooser)
                )
            ),
            self.focus_ring(
                ChooserFocus::Confirm,
                control(
                    "Use project",
                    Tone::Primary,
                    (enabled && self.selected.is_some()).then_some(Message::ConfirmProject)
                )
            ),
        ]
        .spacing(6)
        .align_y(Center);
        let add_row = row![add].spacing(12).align_y(Center).extend(
            self.error
                .as_deref()
                .map(|message| text(message).size(13).width(Fill).into()),
        );
        let body = column![header, column![table, add_row].spacing(6), actions].spacing(18);
        let panel = container(body)
            .padding(24)
            .width(Fill)
            .max_width(760)
            .style(style::chooser_panel);
        container(panel)
            .padding(20)
            .center(Fill)
            .style(style::chooser_scrim)
            .into()
    }

    fn cell(&self, index: usize, target: Target) -> View<'_> {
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
            .width(TARGET_WIDTH)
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

fn target_heading(target: Target) -> View<'static> {
    text(target.to_string())
        .size(12)
        .font(MEDIUM)
        .style(muted)
        .width(TARGET_WIDTH)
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
    use crate::ui::{MIN_WINDOW_SIZE, settings, tests::catalog_app};
    use iced_test::{Simulator, selector::id, simulator::click};

    #[test]
    fn minimum_window_keeps_modal_controls_reachable_and_background_inert()
    -> Result<(), iced_test::Error> {
        let mut app = catalog_app();
        let background = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view())
            .find("Shortcuts")?
            .bounds();
        let _ = app.update(Message::ChooseFolder);
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        ui.find("Add your first project folder below.")?;
        assert!(ui.find("Shortcuts").is_err());
        ui.point_at(background.center());
        ui.simulate(click());
        ui.click("Use project")?;
        ui.click("Add project…")?;
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::AddProject]
        ));

        app.chooser = None;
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
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.view());
        let bounds = Rectangle::with_size(MIN_WINDOW_SIZE);
        assert!(ui.find(hidden_cell_offset(0, Target::Codex)).is_err());
        let last = ui.find(cell_id(7, Target::Codex))?.bounds();
        let list = ui.find(id(PROJECTS))?.bounds();
        assert_eq!(
            ui.find(hidden_cell_offset(7, Target::Codex))?,
            last.center_y() - list.center_y()
        );
        for label in [
            "Choose project",
            "Project",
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
        ui.click("Use project")?;
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [
                Message::SelectProject(0, Target::Codex),
                Message::SelectProject(0, Target::ClaudeCode),
                Message::ConfirmProject
            ]
        ));
        Ok(())
    }
}
