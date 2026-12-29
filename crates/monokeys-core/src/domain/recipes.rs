use super::{
    keycode::Keycode,
    macros::{Macro, MacroAction},
    snapshot::{Combo, TapDance},
};

const TAPPING_TERM: u16 = 200;
const CONTROL: u8 = 1;
const SHIFT: u8 = 2;
const OPTION: u8 = 4;
const COMMAND: u8 = 8;

const RETURN: Keycode = Keycode(0x28);
const ESCAPE: Keycode = Keycode(0x29);
const BACKSPACE: Keycode = Keycode(0x2A);
const TAB: Keycode = Keycode(0x2B);
const SPACE: Keycode = Keycode(0x2C);
const MINUS: Keycode = Keycode(0x2D);
const SEMICOLON: Keycode = Keycode(0x33);
const QUOTE: Keycode = Keycode(0x34);
const GRAVE: Keycode = Keycode(0x35);
const COMMA: Keycode = Keycode(0x36);
const CAPS_LOCK: Keycode = Keycode(0x39);
const DELETE: Keycode = Keycode(0x4C);
const RIGHT: Keycode = Keycode(0x4F);
const LEFT: Keycode = Keycode(0x50);
const UP: Keycode = Keycode(0x52);
const LEFT_CONTROL: Keycode = Keycode(0xE0);
const LEFT_SHIFT: Keycode = Keycode(0xE1);
const RIGHT_SHIFT: Keycode = Keycode(0xE5);
const ONE_SHOT_SHIFT: Keycode = Keycode(0x52A2);
const CAPS_WORD: Keycode = Keycode(0x7C73);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe<T> {
    pub title: &'static str,
    pub detail: &'static str,
    pub content: T,
}

fn letter(symbol: char) -> Keycode {
    Keycode(symbol as u16 - 'A' as u16 + 0x04)
}

fn digit(number: u16) -> Keycode {
    Keycode(0x1D + number)
}

fn with(mods: u8, code: Keycode) -> Keycode {
    code.with_mods(mods).unwrap_or(code)
}

fn shifted(code: u16) -> Keycode {
    with(SHIFT, Keycode(code))
}

fn text(content: &str) -> MacroAction {
    MacroAction::Text(content.into())
}

pub fn macros() -> Vec<Recipe<Macro>> {
    let recipe = |title, detail, content| Recipe {
        title,
        detail,
        content,
    };
    let tap = |mods, code| MacroAction::Tap(with(mods, code));
    vec![
        recipe(
            "Your email",
            "Types your address. Change the text after adding",
            vec![text("you@example.com")],
        ),
        recipe(
            "Screenshot of an area",
            "Select part of the screen and copy it",
            vec![tap(CONTROL | SHIFT | COMMAND, digit(4))],
        ),
        recipe(
            "Paste without formatting",
            "Pastes only the text",
            vec![tap(OPTION | SHIFT | COMMAND, letter('V'))],
        ),
        recipe(
            "Open an app",
            "Searches in Spotlight. Change the name of the app",
            vec![
                tap(COMMAND, SPACE),
                MacroAction::Delay(250),
                text("Terminal"),
                MacroAction::Delay(250),
                MacroAction::Tap(RETURN),
            ],
        ),
        recipe(
            "Copy the line",
            "Selects the whole line and copies it",
            vec![
                tap(COMMAND, LEFT),
                tap(SHIFT | COMMAND, RIGHT),
                tap(COMMAND, letter('C')),
            ],
        ),
        recipe(
            "Duplicate the line",
            "Repeats the current line right below",
            vec![
                tap(COMMAND, LEFT),
                tap(SHIFT | COMMAND, RIGHT),
                tap(COMMAND, letter('C')),
                MacroAction::Tap(RIGHT),
                MacroAction::Tap(RETURN),
                tap(COMMAND, letter('V')),
            ],
        ),
        recipe(
            "Quick reply",
            "A ready answer for messages",
            vec![text("Hi! Thanks for the message. I will reply soon.")],
        ),
        recipe(
            "Git commit",
            "Types the command and waits inside the quotes",
            vec![text("git commit -m \"\""), MacroAction::Tap(LEFT)],
        ),
        recipe(
            "Arrow function",
            "Writes an empty function and enters it",
            vec![
                text("() => {}"),
                MacroAction::Tap(LEFT),
                MacroAction::Tap(RETURN),
            ],
        ),
        recipe(
            "Emoji panel",
            "Opens the emoji picker of macOS",
            vec![tap(CONTROL | COMMAND, SPACE)],
        ),
        recipe(
            "Lock the Mac",
            "Goes to the lock screen",
            vec![tap(CONTROL | COMMAND, letter('Q'))],
        ),
        recipe(
            "Switch app twice",
            "Holds ⌘, taps Tab twice and lets go",
            vec![
                MacroAction::Down(Keycode(0xE3)),
                MacroAction::Tap(TAB),
                MacroAction::Tap(TAB),
                MacroAction::Up(Keycode(0xE3)),
            ],
        ),
        recipe(
            "Git status",
            "Checks repository status right away",
            vec![text("git status"), MacroAction::Tap(RETURN)],
        ),
        recipe(
            "Console log",
            "Types console.log() and places the cursor inside",
            vec![text("console.log()"), MacroAction::Tap(LEFT)],
        ),
        recipe(
            "Markdown code block",
            "Creates a fenced code block and enters it",
            vec![
                text("```"),
                MacroAction::Tap(RETURN),
                MacroAction::Tap(RETURN),
                text("```"),
                MacroAction::Tap(UP),
            ],
        ),
        recipe(
            "Select all and copy",
            "Grabs the whole document in one press",
            vec![tap(COMMAND, letter('A')), tap(COMMAND, letter('C'))],
        ),
        recipe(
            "Reopen closed tab",
            "Brings back the last tab you closed",
            vec![tap(SHIFT | COMMAND, letter('T'))],
        ),
        recipe(
            "Delete the line",
            "Selects the whole line and removes it",
            vec![
                tap(COMMAND, LEFT),
                tap(SHIFT | COMMAND, RIGHT),
                MacroAction::Tap(BACKSPACE),
                MacroAction::Tap(BACKSPACE),
            ],
        ),
    ]
}

pub fn combos() -> Vec<Recipe<Combo>> {
    let recipe = |title, detail, first, second, output| Recipe {
        title,
        detail,
        content: Combo {
            inputs: [first, second, Keycode::NONE, Keycode::NONE],
            output,
        },
    };
    vec![
        recipe(
            "Escape without leaving home",
            "The most famous one among Vim users",
            letter('J'),
            letter('K'),
            ESCAPE,
        ),
        recipe(
            "Caps Word",
            "Both Shifts write ONE word in capitals",
            LEFT_SHIFT,
            RIGHT_SHIFT,
            CAPS_WORD,
        ),
        recipe(
            "Backspace on the home row",
            "Delete without stretching the pinky",
            letter('K'),
            letter('L'),
            BACKSPACE,
        ),
        recipe(
            "Tab with the left hand",
            "Two neighbors become Tab",
            letter('D'),
            letter('F'),
            TAB,
        ),
        recipe(
            "Copy",
            "X and C side by side",
            letter('X'),
            letter('C'),
            with(COMMAND, letter('C')),
        ),
        recipe(
            "Paste",
            "C and V side by side",
            letter('C'),
            letter('V'),
            with(COMMAND, letter('V')),
        ),
        recipe(
            "Undo",
            "Z and X side by side",
            letter('Z'),
            letter('X'),
            with(COMMAND, letter('Z')),
        ),
        recipe(
            "Return",
            "Confirm with the right hand",
            letter('U'),
            letter('I'),
            RETURN,
        ),
        recipe(
            "Underscore",
            "Good for names in code",
            Keycode(0x36),
            Keycode(0x37),
            shifted(0x2D),
        ),
        recipe(
            "Delete word",
            "Removes the previous word quickly",
            letter('I'),
            letter('O'),
            with(OPTION, BACKSPACE),
        ),
        recipe(
            "Forward delete",
            "Delete right from the home row",
            letter('L'),
            SEMICOLON,
            DELETE,
        ),
        recipe(
            "Cut",
            "Z and C with the left hand",
            letter('Z'),
            letter('C'),
            with(COMMAND, letter('X')),
        ),
        recipe(
            "Save",
            "A and S side by side",
            letter('A'),
            letter('S'),
            with(COMMAND, letter('S')),
        ),
        recipe(
            "Spotlight",
            "Quick search right on the home row",
            letter('F'),
            letter('G'),
            with(COMMAND, SPACE),
        ),
        recipe(
            "Dash / Hyphen",
            "Easy hyphen for code and prose",
            letter('M'),
            COMMA,
            MINUS,
        ),
    ]
}

pub fn tap_dances() -> Vec<Recipe<TapDance>> {
    let recipe =
        |title, detail, [on_tap, on_hold, on_double_tap, on_tap_hold]: [Keycode; 4]| Recipe {
            title,
            detail,
            content: TapDance {
                on_tap,
                on_hold,
                on_double_tap,
                on_tap_hold,
                tapping_term: TAPPING_TERM,
            },
        };
    let none = Keycode::NONE;
    let command = |symbol| with(COMMAND, letter(symbol));
    vec![
        recipe(
            "Shift that locks",
            "Tap: next letter in capitals. Hold: Shift. Twice: Caps Lock",
            [ONE_SHOT_SHIFT, LEFT_SHIFT, CAPS_LOCK, none],
        ),
        recipe(
            "Escape and Control",
            "Tap: Esc. Hold: Control. Twice: Caps Lock",
            [ESCAPE, LEFT_CONTROL, CAPS_LOCK, none],
        ),
        recipe(
            "Copy, paste and cut",
            "Tap copies, twice pastes, hold cuts",
            [command('C'), command('X'), command('V'), none],
        ),
        recipe(
            "One key for the music",
            "Tap: play. Twice: next. Hold: mute. Tap and hold: previous",
            [Keycode(0xAE), Keycode(0xA8), Keycode(0xAB), Keycode(0xAC)],
        ),
        recipe(
            "All the brackets",
            "Tap: (. Twice: [. Hold: {",
            [shifted(0x26), shifted(0x2F), Keycode(0x2F), none],
        ),
        recipe(
            "Quotes",
            "Tap: single quote. Twice: double quotes. Hold: backtick",
            [QUOTE, Keycode(0x35), with(SHIFT, QUOTE), none],
        ),
        recipe(
            "Layer that stays",
            "Hold: layer 1 for a moment. Twice: turns it on or off",
            [none, Keycode::momentary(1), Keycode::toggle_layer(1), none],
        ),
        recipe(
            "Start and end of the line",
            "Tap: start. Twice: end. Hold: select to the end",
            [
                with(COMMAND, LEFT),
                with(COMMAND | SHIFT, RIGHT),
                with(COMMAND, RIGHT),
                none,
            ],
        ),
        recipe(
            "Spotlight and Launcher",
            "Tap: Spotlight. Twice: Opt+Space. Hold: switch app",
            [
                with(COMMAND, SPACE),
                with(COMMAND, TAB),
                with(OPTION, SPACE),
                none,
            ],
        ),
        recipe(
            "Window switcher",
            "Tap: next app. Twice: next window. Hold: Mission Control",
            [
                with(COMMAND, TAB),
                with(CONTROL, UP),
                with(COMMAND, GRAVE),
                none,
            ],
        ),
        recipe(
            "Undo, redo and save",
            "Tap: undo. Twice: redo. Hold: save",
            [
                command('Z'),
                command('S'),
                with(COMMAND | SHIFT, letter('Z')),
                none,
            ],
        ),
        recipe(
            "Smart delete",
            "Tap: backspace. Twice: delete word. Hold: forward delete",
            [BACKSPACE, DELETE, with(OPTION, BACKSPACE), none],
        ),
        recipe(
            "Browser tabs",
            "Tap: new tab. Twice: reopen tab. Hold: close tab",
            [
                command('T'),
                command('W'),
                with(COMMAND | SHIFT, letter('T')),
                none,
            ],
        ),
        recipe(
            "Screenshot hub",
            "Tap: area. Twice: full screen. Hold: capture menu",
            [
                with(COMMAND | SHIFT, digit(4)),
                with(COMMAND | SHIFT, digit(5)),
                with(COMMAND | SHIFT, digit(3)),
                none,
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::macros::{decode_all, encode_all};

    #[test]
    fn every_macro_survives_the_trip_to_the_keyboard() {
        let wanted: Vec<Macro> = macros().into_iter().map(|recipe| recipe.content).collect();
        let bytes = encode_all(&wanted, 868).unwrap();
        assert_eq!(decode_all(&bytes, wanted.len()), wanted);
    }

    #[test]
    fn recipes_show_the_keys_they_promise() {
        let find = |title| macros().into_iter().find(|recipe| recipe.title == title);
        assert_eq!(
            find("Screenshot of an area").unwrap().content,
            [MacroAction::Tap(Keycode(0x0B21))]
        );
        let labels: Vec<_> = combos()
            .iter()
            .map(|recipe| {
                let [first, second, ..] = recipe.content.inputs.map(Keycode::tap_label);
                format!("{first}+{second}={}", recipe.content.output.tap_label())
            })
            .collect();
        assert_eq!(
            &labels[..9],
            [
                "J+K=Esc",
                "L ⇧+R ⇧=CapsWrd",
                "K+L=⌫",
                "D+F=Tab",
                "X+C=⌘C",
                "C+V=⌘V",
                "Z+X=⌘Z",
                "U+I=Return",
                ",+.=_"
            ]
        );
        let brackets = tap_dances()[4].content;
        assert_eq!(
            [brackets.on_tap, brackets.on_double_tap, brackets.on_hold].map(Keycode::tap_label),
            ["(", "[", "{"]
        );
    }

    #[test]
    fn combos_never_share_the_same_keys() {
        let mut pairs: Vec<_> = combos()
            .iter()
            .map(|recipe| recipe.content.inputs.map(|code| code.0))
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        assert_eq!(pairs.len(), combos().len());
    }
}
