use indent::indent_by;
use serde::Deserialize;
use std::io::{BufWriter, Write};

use crate::{*, pieces::*};

#[derive(Debug, Deserialize)]
pub struct YamlGame {
    data: GameData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
    #[serde(default)]
    pieces: Vec<YamlPieces>
}

impl YamlGame {
    pub fn resolve(self) -> Result<Game, GameReadError> {
        let states = Rc::new(States::new(self.states));
        Ok(Game {
            data: self.data,
            states: states.clone(),
            events: self.events,
            pieces: self.pieces
                .into_iter()
                .map(|p| p.resolve(Some(states.clone())))
                .collect::<Result<Vec<_>, _>>()?
        })
    }
}

pub struct Game {
    data: GameData,
    states: Rc<States>,
    events: Vec<Event>,
    pieces: Vec<Pieces>
}

impl Game {
    pub fn from_path(path: &str) -> Result<Self, GameReadError> {
        let game: YamlGame = serde_saphyr::from_reader(
            std::fs::File::open(path)?
        )?;

        Ok(game.resolve()?)
    }

    fn js_load_children(&self) -> Result<String, GameBuildError> {
        let load_fns = self.pieces.iter()
            .map(|p| Ok(format!("{};", p.js_load_call()?)))
            .collect::<Result<Vec<_>, GameBuildError>>()?;

        Ok(load_fns.join("\n"))
    }

    pub fn build(&self, target_dirpath: &str) -> Result<(), GameBuildError> {
        let html_contents = indoc::formatdoc! {r#"
            <!DOCTYPE html>
            <html lang="en">
            <head>
                <meta charset="UTF-8">
                <meta name="viewport" content="width=device-width, initial-scale=1.0">
                <link rel="stylesheet" href="styles.css">
                <title>{}</title>
            </head>
            <body>
                <div id="Game"></div>
                <script type="module" src="script.js"></script>
            </body>
            </html>
        "#, self.data.title}.trim_end().to_string();
        std::fs::write(&format!("{target_dirpath}/index.html"), html_contents)?;

        let mut js_writer = BufWriter::new(
            std::fs::OpenOptions::new()
                .append(true)
                .open(&format!("{target_dirpath}/script.js"))?
        );

        let states = self.states.all_state_names();
        let state_inits = indent_by(4, self.states.js_register("game")?);

        let register_events = indent_by(4, self.events.iter()
            .map(|e| e.js_register())
            .collect::<Vec<_>>()
            .join("\n")
        );
        let load_children = {
            let children_load_calls = self.js_load_children()?;
            indent_by(4, children_load_calls)
        };
        let snapshots = indent_by(8, self.states
            .own_state_names()
            .iter()
            .map(|s| {
                indoc::formatdoc! {r#"
                    {s}: slf.states.{s}.snapshot(),
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
        );
        let mutate_funcs = indent_by(8, self.states
            .own_state_names()
            .iter()
            .map(|s| {
                indoc::formatdoc! {r#"
                    set_{s}: (mutation) => slf.states.{s}.mutate(mutation),
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
        );
        let state_funcs = self.states.js_set_funcs("game");
        let validate_funcs = self.states.js_validate_funcs("game");
        let mut js_load_fn = indoc::formatdoc! {r##"
            function load_Game() {{
                let slf = {{
                    element: document.querySelector("#Game"),
                    unloads: [],
                    states: Object.create(null),
                    events: Object.create(null),
                }};
                // Lets inner scopes shadow `slf`
                let slf_old = slf;

                let subscriptions = {{}};

                let inherited_state_setters = {{}};
                let inherited_state_snapshots = () => {{ return {{}} }};
                let state_setters = {{
                    {mutate_funcs}
                }};
                let state_snapshots = () => {{ return {{
                    {snapshots}
                }} }};

                let old_inherited_state_setters = inherited_state_setters;
                let old_state_setters = state_setters;
                let old_inherited_state_snapshots = inherited_state_snapshots;
                let old_state_snapshots = state_snapshots;

                // States
                {state_inits}

                // Events
                {register_events}

                // Children
                {load_children}

                for (const [dep, subs] of Object.entries(subscriptions)) {{
                    slf.unloads.push(slf.states[dep].subscribe(() => {{
                        subs.forEach((sub) => sub());
                    }}))
                }}
            }}

            {state_funcs}

            {validate_funcs}
        "##}.trim_end().to_string();
        js_load_fn.push_str("\n\n");
        js_writer.write_all(js_load_fn.as_bytes())?;

        for piece in &self.pieces {
            piece.js_load_fn(&mut js_writer)?;
        }

        js_writer.flush().unwrap();

        Ok(())
    }
}

#[serde_inline_default::serde_inline_default]
#[derive(Debug, Deserialize)]
struct GameData {
    #[serde_inline_default("My Game".to_string())]
    title: String,
}
