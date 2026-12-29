//! Colors, sizes and motion that widgets share. Set `ui.theme` to change all of them.

use crate::*;

defaults! {
    #[derive(Clone, Copy, Debug)]
    pub struct Theme {
        pub bg: Color = rgb(0x141113),
        pub panel: Color = rgb(0x1d181b),
        pub raised: Color = rgb(0x2a2327),
        pub hover: Color = rgb(0x362d32),
        pub line: Color = rgb(0x3d3338),
        pub text: Color = rgb(0xf4eef0),
        pub muted: Color = rgb(0xa8989f),
        pub accent: Color = rgb(0xd11f3a),
        pub accent_text: Color = WHITE,
        pub danger: Color = rgb(0xff5c5c),
        pub good: Color = rgb(0x4cc38a),
        /// Around what has the focus from the keyboard
        pub ring: Color = rgb(0xff8a99),
        /// What's behind a dialog
        pub shade: Color = rgba(0x000000a0),
        /// Height of buttons, fields and the like
        pub control: f32 = 32.0,
        pub size: f32 = 14.0,
        /// Of all text, like `spacing` and `line_height` of a style
        pub spacing: f32 = 0.0,
        pub line_height: f32 = UNSET,
        pub radius: f32 = 8.0,
        pub gap: f32 = 8.0,
        /// How blurred what's behind menus, popovers, dialogs and toasts is, when `panel` lets it shine through
        pub panel_blur: f32 = 24.0,
        /// Position and size
        pub layout_motion: Motion = Motion::Spring { response : 0.35 , bounce : 0.0 },
        /// Everything else
        pub motion: Motion = Motion::Spring { response : 0.18 , bounce : 0.0 },
    }
}

impl Theme {
    pub fn dark() -> Theme {
        todo!()
    }

    pub fn light() -> Theme {
        todo!()
    }

    /// Its colors made around another accent, with text on it that can be read.
    pub fn with_accent(self, accent: Color) -> Theme {
        todo!()
    }

    /// The color a tone stands for, for text and borders on the background.
    pub fn of(self, tone: Tone) -> Color {
        todo!()
    }
}
