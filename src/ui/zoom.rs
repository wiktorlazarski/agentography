use iced::{
    Element, Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, renderer, widget::Tree},
    keyboard::{self, Key, Modifiers},
};

use super::Message;

#[derive(Debug, Clone, Copy)]
pub(super) enum Action {
    Increase,
    Decrease,
    Reset,
}

impl Action {
    pub(super) fn apply(self, percent: u8) -> u8 {
        match self {
            Self::Increase => (percent + 10).min(150),
            Self::Decrease => (percent - 10).max(80),
            Self::Reset => 100,
        }
    }

    pub(super) fn from_event(event: &Event) -> Option<Self> {
        let Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key,
            modifiers,
            ..
        }) = event
        else {
            return None;
        };
        let chord = *modifiers - Modifiers::SHIFT;
        if chord != Modifiers::CTRL && chord != Modifiers::COMMAND {
            return None;
        }
        match modified_key.as_ref() {
            Key::Character("+" | "=") => Some(Self::Increase),
            Key::Character("-" | "−") => Some(Self::Decrease),
            Key::Character("0") => Some(Self::Reset),
            _ => None,
        }
    }
}

// A subscription runs after widget input. Capture the chord first so it cannot edit the search.
pub(super) fn shortcuts() -> Element<'static, Message> {
    Element::new(ZoomShortcuts)
}

struct ZoomShortcuts;

impl Widget<Message, Theme, Renderer> for ZoomShortcuts {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::ZERO)
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        if let Some(action) = Action::from_event(event) {
            shell.publish(Message::Zoom(action));
            shell.capture_event();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{MIN_WINDOW_SIZE, settings, tests::catalog_app};
    use iced_test::{Simulator, selector::id};

    fn press(key: &str, modified_key: &str, modifiers: Modifiers) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character(key.into()),
            modified_key: Key::Character(modified_key.into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: Some(modified_key.into()),
            repeat: false,
        })
    }

    #[test]
    fn zoom_chords_preserve_focused_search_and_work_in_the_chooser() -> Result<(), iced_test::Error>
    {
        let mut app = catalog_app();
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.themed_view());
        ui.click(id("search"))?;
        ui.typewrite("w");
        ui.simulate([
            press("=", "+", Modifiers::CTRL | Modifiers::SHIFT),
            press("=", "=", Modifiers::CTRL),
            press("-", "-", Modifiers::COMMAND),
        ]);
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.query, "w");
        assert_eq!(app.zoom_percent, 110);
        let _ = app.update(Message::ChooseFolder);
        assert!(app.chooser.is_some());
        let mut ui = Simulator::with_size(settings(), MIN_WINDOW_SIZE, app.themed_view());
        ui.simulate([press("0", "0", Modifiers::COMMAND)]);
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.zoom_percent, 100);
        assert!(app.chooser.is_some());
        Ok(())
    }

    #[test]
    fn repeated_zoom_stops_at_bounds_and_altgr_is_available_for_typing() {
        let mut app = catalog_app();
        for (action, limit) in [(Action::Increase, 150), (Action::Decrease, 80)] {
            for _ in 0..20 {
                let _ = app.update(Message::Zoom(action));
            }
            assert_eq!(app.zoom_percent, limit);
        }
        for modifiers in [Modifiers::NONE, Modifiers::CTRL | Modifiers::ALT] {
            assert!(Action::from_event(&press("=", "=", modifiers)).is_none());
        }
    }
}
