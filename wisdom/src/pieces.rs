use std::{collections::{HashMap, HashSet}, io::Write, rc::Rc};
use indent::indent_by;
use serde::Deserialize;

pub mod button;
pub use button::*;
pub mod custom_piece;
pub use custom_piece::*;
pub mod game;
pub use game::*;
pub mod generator;
pub use generator::*;
pub mod layout;
pub use layout::*;
pub mod section;
pub use section::*;
pub mod text;
pub use text::*;
pub mod view;
pub use view::*;

use crate::*;

pub(crate) fn js_inits_and_subs(
    bindings: &[(&str, &BindingWithDeps, DataSetMethod)], 
    piece_id: &str,
    js_func_prefix: &str
) -> Result<(String, String), GameReadError> {
    let mut data_inits = Vec::new();
    let mut data_subscriptions = Vec::new();

    let mut deps = HashSet::new();

    for (name, binding, set_method) in bindings {
        deps.extend(binding.deps());

        let init = set_method.js_set(&indoc::formatdoc! {r#"
            {js_func_prefix}_{name}${piece_id}(inherited_state_snapshots())
        "#}.trim_end().to_string());

        let subs = binding.js_register_subs(name, piece_id, &set_method);

        data_inits.push(indoc::formatdoc! {r#"
            {init};
            {subs}
        "#}.trim_end().to_string());
    }

    for dep in deps {
        data_subscriptions.push(indoc::formatdoc! {r#"
            slf.unloads.push(slf.states.{dep}.subscribe(() => {{
                subscriptions.{dep}.forEach((sub) => sub());
            }}))
        "#}.trim_end().to_string());
    }

    Ok((data_inits.join(";\n\n"), data_subscriptions.join(";\n")))
}

pub enum DataSetMethod {
    Variable(String),
    Function(String),
    Custom(Box<dyn Fn(&str) -> String>),
}

impl DataSetMethod {
    pub fn js_set(&self, value: &str) -> String {
        match self {
            Self::Variable(v) => format!("{v} = {value}"),
            Self::Function(f) => format!("{f}({value})"),
            Self::Custom(c) => c(value),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
enum YamlPieces {
    Button(YamlButton),
    Custom(YamlCustomPiece),
    Generator(YamlGenerator),
    Layout(YamlLayout),
    Section(YamlSection),
    Text(YamlText),
    View(YamlView),
}

impl YamlPieces {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<Pieces, GameReadError> {
        Ok(match self {
            YamlPieces::Button(b) => Pieces::Button(b.resolve(inherited_states)?),
            YamlPieces::Custom(c) => Pieces::Custom(c.resolve(inherited_states)?),
            YamlPieces::Generator(g) => Pieces::Generator(g.resolve(inherited_states)?),
            YamlPieces::Layout(l) => Pieces::Layout(l.resolve(inherited_states)?),
            YamlPieces::Section(s) => Pieces::Section(s.resolve(inherited_states)?),
            YamlPieces::Text(t) => Pieces::Text(t.resolve(inherited_states)?),
            YamlPieces::View(v) => Pieces::View(v.resolve(inherited_states)?),
        })
    }
}

/// Exists to allow collection pieces (e.g. `View`) to hold all types of pieces
/// polymorphically, without using trait objects. This is important because trait objects
/// are very difficult to deserialize.
#[derive(Debug)]
enum Pieces {
    Button(Button),
    Custom(CustomPiece),
    Generator(Generator),
    Layout(Layout),
    Section(Section),
    Text(Text),
    View(View),
}

impl Pieces {
    pub fn html_skeleton(&self) -> String {
        match self {
            Pieces::Button(button) => button.html_skeleton(),
            Pieces::Custom(custom_piece) => custom_piece.html_skeleton(),
            Pieces::Generator(generator) => generator.html_skeleton(),
            Pieces::Layout(layout) => layout.html_skeleton(),
            Pieces::Section(section) => section.html_skeleton(),
            Pieces::Text(text) => text.html_skeleton(),
            Pieces::View(view) => view.html_skeleton(),
        }
    }

    pub fn js_load_fn(&self, writer: &mut std::io::BufWriter<std::fs::File>) -> Result<(), GameBuildError> {
        match self {
            Pieces::Button(button) => button.js_load_fn(writer),
            Pieces::Custom(custom_piece) => custom_piece.js_load_fn(writer),
            Pieces::Generator(generator) => generator.js_load_fn(writer),
            Pieces::Layout(layout) => layout.js_load_fn(writer),
            Pieces::Section(section) => section.js_load_fn(writer),
            Pieces::Text(text) => text.js_load_fn(writer),
            Pieces::View(view) => view.js_load_fn(writer),
        }
    }

    pub fn js_load_call(&self) -> Result<String, GameBuildError> {
        match self {
            Pieces::Button(button) => button.js_load_call(),
            Pieces::Custom(custom_piece) => custom_piece.js_load_call(),
            Pieces::Generator(generator) => generator.js_load_call(),
            Pieces::Layout(layout) => layout.js_load_call(),
            Pieces::Section(section) => section.js_load_call(),
            Pieces::Text(text) => text.js_load_call(),
            Pieces::View(view) => view.js_load_call(),
        }
    }
}

pub trait PieceData {
    fn plain_data(&self) -> String {
        String::new()
    }

    fn binding_data(&self) -> Vec<(&str, &BindingWithDeps, DataSetMethod)> {
        Vec::new()
    }

    fn callback_data(&self) -> Vec<(&str, &CallbackWithParams, DataSetMethod)> {
        Vec::new()
    }

    fn js_bind_funcs(&self, piece_id: &str) -> String {
        let mut funcs = Vec::new();

        for (name, binding, _) in self.binding_data() {
            let source = indent_by(4, binding.source());

            funcs.push(indoc::formatdoc! {r#"
                function bind_{name}${piece_id}($) {{
                    {source}
                }}
            "#}.trim_end().to_string());
        }

        funcs.join("\n\n")
    }

    fn js_callback_funcs(&self, piece_id: &str) -> String {
        let mut funcs = Vec::new();

        for (name, callback, _) in self.callback_data() {
            let params = indent_by(4, callback.params().join(",\n"));
            let source = indent_by(4, callback.source());

            funcs.push(indoc::formatdoc! {r#"
                function callback_{name}${piece_id}(
                    $,
                    {params}
                )
                {{
                    {source}
                }}
            "#}.trim_end().to_string());
        }

        funcs.join("\n\n")
    }

    fn js_register(&self, piece_id: &str) -> Result<(String, String), GameReadError> {
        let (inits, subs) = js_inits_and_subs(&self.binding_data(), piece_id, "bind")?;

        // `js_inits_and_subs` can only receive binding data, so the inits it returns only includes
        // binding data. We must aggregate it with inits for callback data (which don't have subs).
        let mut callback_inits = Vec::new();
        for (name, callback, set_method) in self.callback_data() {
            let callback_list = callback.params().join(", ");
            callback_inits.push(set_method.js_set(&indoc::formatdoc! {r#"
                ({callback_list}) => callback_{name}${piece_id}(
                    {{
                        ...inherited_state_snapshots(), ...inherited_state_setters,
                        ...state_snapshots(), ...state_setters
                    }},
                    {callback_list}
                )
            "#}.trim_end().to_string()));
        }
        let callback_inits = callback_inits.join(";\n");
        let inits = indoc::formatdoc! {r#"
            {inits}
            {callback_inits}
        "#}.trim_end().to_string();

        Ok((inits, subs))
    }
}

trait Piece {
    type Data: PieceData;

    fn states(&self) -> &States;
    fn events(&self) -> &[Event];
    fn data(&self) -> &Self::Data;
    fn piece_id(&self) -> String;
    fn piece_name(&self) -> String;
    fn html_tag(&self) -> String;

    fn html_skeleton(&self) -> String {
        format!(r#""<{tag} id=\"{id}$" + sub_id + "\" class=\"_p_{class}\"></{tag}>""#, tag = self.html_tag(), id = self.piece_id(), class = self.piece_name())
    }

    /// Most pieces are terminal, meaning they don't have children. Override
    /// the default implementation for collection pieces.
    fn children(&self) -> Option<&[Pieces]> {
        None
    }

    /// Most pieces are terminal, meaning they don't have children. Override
    /// the default implementation for collection pieces.
    fn js_load_children(&self) -> Result<Option<String>, GameBuildError> {
        Ok(None)
    }

    fn extra_slf_props(&self) -> Result<Option<String>, GameBuildError> {
        Ok(None)
    }

    fn pre_ramble(&self) -> Option<String> {
        None
    }

    fn js_load_fn(&self, writer: &mut std::io::BufWriter<std::fs::File>) -> Result<(), GameBuildError> {
        let plain_data = indent_by(4, self.data().plain_data());
        let (mut data_inits, mut data_subscriptions) = self.data().js_register(&self.piece_id())?;
        data_inits = indent_by(4, data_inits);
        data_subscriptions = indent_by(4, data_subscriptions);

        let (mut state_inits, mut state_subscriptions) = self.states().js_register(&self.piece_id())?;
        state_inits = indent_by(4, state_inits);
        state_subscriptions = indent_by(4, state_subscriptions);

        let piece_id = self.piece_id();
        let html_tag = self.html_tag();
        let piece_name = self.piece_name();
        let mutate_funcs = indent_by(8, self.states()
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
        let inherited_mutate_funcs = indent_by(8, self.states()
            .inherited_state_names()
            .iter()
            .map(|s| {
                indoc::formatdoc! {r#"
                    set_{s}: (mutation) => slf.states.{s}.mutate(mutation),
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
        );
        let snapshots = indent_by(8, self.states()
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
        let inherited_snapshots = indent_by(8, self.states()
            .inherited_state_names()
            .iter()
            .map(|s| {
                indoc::formatdoc! {r#"
                    {s}: slf.states.{s}.snapshot(),
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
        );
        let extra_props = if let Some(props) = self.extra_slf_props()? {
            indent_by(8, props)
        } else {
            String::new()
        };
        let pre_ramble = if let Some(pre_ramble) = self.pre_ramble() {
            indent_by(4, pre_ramble)
        } else {
            String::new()
        };
        let register_events = indent_by(4, self.events().iter()
            .map(|e| e.js_register())
            .collect::<Vec<_>>()
            .join("\n")
        );
        let load_children = {
            if let Some(children_load_calls) = self.js_load_children()? {
                indent_by(4, children_load_calls)
            } else {
                "".to_string()
            }
        };
        let bind_funcs = self.data().js_bind_funcs(&piece_id);
        let callback_funcs = self.data().js_callback_funcs(&piece_id);
        let state_funcs = self.states().js_set_funcs(&piece_id);
        let validate_funcs = self.states().js_validate_funcs(&piece_id);
        let mut js_load_fn = indoc::formatdoc! {r##"
            function load_{piece_id}(parent) {{
                let slf = {{
                    element: document.createElement("{html_tag}"),
                    unloads: [],
                    unload: function() {{
                        this.unloads.forEach((u) => {{
                            u();
                        }});
                    }},
                    states: Object.create(parent.states),
                    events: Object.create(parent.events),

                    // Extra properties
                    {extra_props}
                }};
                // Lets inner scopes shadow `slf`
                let slf_old = slf;

                // Sart of pre-ramble
                {pre_ramble}
                // End of pre-ramble

                let sub_id = gen_sub_id();
                slf.element.id = "{piece_id}$" + sub_id;
                slf.element.className = "_p_{piece_name}";
                parent.element.appendChild(slf.element);

                let subscriptions = {{}};

                let inherited_state_setters = {{
                    {inherited_mutate_funcs}
                }};
                let inherited_state_snapshots = () => {{ return {{
                    {inherited_snapshots}
                }} }};

                // States
                {state_inits}

                let state_setters = {{
                    {mutate_funcs}
                }};
                let state_snapshots = () => {{ return {{
                    {snapshots}
                }} }};

                // Events
                {register_events}

                // Data initializations
                {plain_data}
                {data_inits}

                // State subscriptions
                {state_subscriptions}
                {data_subscriptions}

                // Children
                {load_children}

                return () => {{
                    slf.unload();
                }};
            }}

            {callback_funcs}

            {bind_funcs}

            {state_funcs}

            {validate_funcs}
        "##}.trim_end().to_string();
        js_load_fn.push_str("\n\n");
        writer.write_all(js_load_fn.as_bytes())?;

        if let Some(children) = self.children() {
            for child in children {
                child.js_load_fn(writer)?;
            }
        }

        Ok(())
    }

    fn js_load_call(&self) -> Result<String, GameBuildError> {
        Ok(format!("load_{}(slf)", self.piece_id()))
    }
}
