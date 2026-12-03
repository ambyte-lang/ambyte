//! Key templates of Echo ruling C019, as a lawpack adapter declares them for one graph intrinsic.
//!
//! The `ambyte-tariff/3` decision (`docs/design/ambyte-tariff-3-decision.md`, rule 4) puts the map from a
//! graph intrinsic's operand paths to C019 key templates in the adapter. A template here is C019's
//! template (`{mode, warp, class?, local?, sub?}`), except that an `input` component is a path into the
//! *effect's* input value, not the invocation's. The compiler rewrites those paths into invocation-input
//! paths when it builds an intent's declaration.
//!
//! The canonical encoding is C019's: `mode` 0 (read) or 1 (write); `class` 0 node, 1 edge, 2 node
//! attachment, 3 edge attachment, 4 outgoing range; a component `{"input": [text, ..]}` (one to eight
//! fields) or `{"const": bytes32}`. Components fill left to right, and only attachment and range classes
//! take `sub`.

use std::collections::BTreeSet;

use crate::canonical::CanonicalValue;

/// The most fields an input path can name (C019 rule 2).
pub const MAX_INPUT_PATH_FIELDS: usize = 8;
/// The most templates one declaration can hold (C019 rule 2).
pub const MAX_KEY_TEMPLATES: usize = 256;

/// Whether a key reserves a read or a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectKeyMode {
    Read,
    Write,
}

/// The class of a slot path (C019 rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectKeyClass {
    Node,
    Edge,
    NodeAttachment,
    EdgeAttachment,
    OutgoingRange,
}

impl EffectKeyClass {
    fn code(self) -> u8 {
        match self {
            Self::Node => 0,
            Self::Edge => 1,
            Self::NodeAttachment => 2,
            Self::EdgeAttachment => 3,
            Self::OutgoingRange => 4,
        }
    }

    fn from_code(code: i128) -> Option<Self> {
        Some(match code {
            0 => Self::Node,
            1 => Self::Edge,
            2 => Self::NodeAttachment,
            3 => Self::EdgeAttachment,
            4 => Self::OutgoingRange,
            _ => return None,
        })
    }

    /// The authoring name of the class.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "node" => Self::Node,
            "edge" => Self::Edge,
            "nodeAttachment" => Self::NodeAttachment,
            "edgeAttachment" => Self::EdgeAttachment,
            "outgoingRange" => Self::OutgoingRange,
            _ => return None,
        })
    }

    fn has_sub(self) -> bool {
        matches!(
            self,
            Self::NodeAttachment | Self::EdgeAttachment | Self::OutgoingRange
        )
    }
}

/// One component of a key path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectKeyComponent {
    /// A path of one to eight map fields into an input value.
    Input(Vec<String>),
    /// A 32-byte constant.
    Constant([u8; 32]),
}

/// One C019 key template.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EffectKeyTemplate {
    pub mode: EffectKeyMode,
    pub warp: EffectKeyComponent,
    pub class: Option<EffectKeyClass>,
    pub local: Option<EffectKeyComponent>,
    pub sub: Option<EffectKeyComponent>,
}

/// Why a template list is refused. The text names the first broken rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectKeyTemplateError(pub String);

fn refuse<T>(why: impl Into<String>) -> Result<T, EffectKeyTemplateError> {
    Err(EffectKeyTemplateError(why.into()))
}

impl EffectKeyTemplate {
    /// Check C019's shape rules: `local` needs `class`, `sub` needs `local` and a class that has a sub
    /// component, and each input path has one to eight non-empty fields.
    ///
    /// # Errors
    /// [`EffectKeyTemplateError`] naming the first broken rule.
    pub fn validate(&self) -> Result<(), EffectKeyTemplateError> {
        if self.local.is_some() && self.class.is_none() {
            return refuse("`local` without `class`");
        }
        if self.sub.is_some() {
            if self.local.is_none() {
                return refuse("`sub` without `local`");
            }
            if !self.class.is_some_and(EffectKeyClass::has_sub) {
                return refuse("`sub` on a class without a sub component");
            }
            // An attachment sub is a plane: a constant naming alpha (`[0; 32]`) or beta (`[1, 0, ..]`).
            if matches!(
                self.class,
                Some(EffectKeyClass::NodeAttachment | EffectKeyClass::EdgeAttachment)
            ) && !matches!(&self.sub, Some(EffectKeyComponent::Constant(plane))
                if plane[1..].iter().all(|b| *b == 0) && plane[0] <= 1)
            {
                return refuse("an attachment `sub` that names the alpha or beta plane");
            }
        }
        for component in [Some(&self.warp), self.local.as_ref(), self.sub.as_ref()]
            .into_iter()
            .flatten()
        {
            if let EffectKeyComponent::Input(path) = component {
                if path.is_empty() || path.len() > MAX_INPUT_PATH_FIELDS {
                    return refuse("an input path of one to eight fields");
                }
                if path.iter().any(String::is_empty) {
                    return refuse("non-empty input path fields");
                }
            }
        }
        Ok(())
    }

    /// C019's canonical template value.
    #[must_use]
    pub fn to_canonical(&self) -> CanonicalValue {
        let mut fields = vec![
            (
                text("mode"),
                CanonicalValue::Integer(match self.mode {
                    EffectKeyMode::Read => 0,
                    EffectKeyMode::Write => 1,
                }),
            ),
            (text("warp"), component_value(&self.warp)),
        ];
        if let Some(class) = self.class {
            fields.push((text("class"), CanonicalValue::Integer(class.code().into())));
        }
        if let Some(local) = &self.local {
            fields.push((text("local"), component_value(local)));
        }
        if let Some(sub) = &self.sub {
            fields.push((text("sub"), component_value(sub)));
        }
        CanonicalValue::Map(fields)
    }

    /// Decode one canonical template value.
    ///
    /// # Errors
    /// [`EffectKeyTemplateError`] for an unknown or duplicate field, an unknown mode or class, a
    /// malformed component, or a broken shape rule.
    pub fn from_canonical(value: &CanonicalValue) -> Result<Self, EffectKeyTemplateError> {
        let CanonicalValue::Map(entries) = value else {
            return refuse("a template map");
        };
        let mut seen = BTreeSet::new();
        let (mut mode, mut warp, mut class, mut local, mut sub) = (None, None, None, None, None);
        for (key, value) in entries {
            let CanonicalValue::Text(key) = key else {
                return refuse("text template keys");
            };
            if !seen.insert(key.as_str()) {
                return refuse(format!("one `{key}`"));
            }
            match key.as_str() {
                "mode" => {
                    mode = Some(match value {
                        CanonicalValue::Integer(0) => EffectKeyMode::Read,
                        CanonicalValue::Integer(1) => EffectKeyMode::Write,
                        _ => return refuse("`mode` 0 or 1"),
                    });
                }
                "class" => {
                    let CanonicalValue::Integer(code) = value else {
                        return refuse("an integer `class`");
                    };
                    class = Some(
                        EffectKeyClass::from_code(*code)
                            .ok_or_else(|| EffectKeyTemplateError("`class` 0 to 4".into()))?,
                    );
                }
                "warp" => warp = Some(component(value)?),
                "local" => local = Some(component(value)?),
                "sub" => sub = Some(component(value)?),
                other => return refuse(format!("no field `{other}`")),
            }
        }
        let template = Self {
            mode: mode.ok_or_else(|| EffectKeyTemplateError("a `mode`".into()))?,
            warp: warp.ok_or_else(|| EffectKeyTemplateError("a `warp`".into()))?,
            class,
            local,
            sub,
        };
        template.validate()?;
        Ok(template)
    }
}

/// Decode and check a template list: at most 256 templates, none duplicated.
///
/// # Errors
/// [`EffectKeyTemplateError`] for a malformed template, a duplicate or too many templates.
pub fn templates_from_canonical(
    value: &CanonicalValue,
) -> Result<Vec<EffectKeyTemplate>, EffectKeyTemplateError> {
    let CanonicalValue::Array(values) = value else {
        return refuse("a template array");
    };
    let templates = values
        .iter()
        .map(EffectKeyTemplate::from_canonical)
        .collect::<Result<Vec<_>, _>>()?;
    check_list(&templates)?;
    Ok(templates)
}

/// Check a template list's size and uniqueness.
///
/// # Errors
/// [`EffectKeyTemplateError`] for a duplicate or more than 256 templates.
pub fn check_list(templates: &[EffectKeyTemplate]) -> Result<(), EffectKeyTemplateError> {
    if templates.len() > MAX_KEY_TEMPLATES {
        return refuse("at most 256 templates");
    }
    let distinct = templates.iter().collect::<BTreeSet<_>>();
    if distinct.len() != templates.len() {
        return refuse("no duplicate template");
    }
    Ok(())
}

fn text(value: &str) -> CanonicalValue {
    CanonicalValue::Text(value.to_owned())
}

fn component_value(component: &EffectKeyComponent) -> CanonicalValue {
    match component {
        EffectKeyComponent::Input(path) => CanonicalValue::Map(vec![(
            text("input"),
            CanonicalValue::Array(path.iter().map(|field| text(field)).collect()),
        )]),
        EffectKeyComponent::Constant(bytes) => {
            CanonicalValue::Map(vec![(text("const"), CanonicalValue::Bytes(bytes.to_vec()))])
        }
    }
}

fn component(value: &CanonicalValue) -> Result<EffectKeyComponent, EffectKeyTemplateError> {
    let CanonicalValue::Map(entries) = value else {
        return refuse("a component map");
    };
    let [(CanonicalValue::Text(kind), value)] = entries.as_slice() else {
        return refuse("a component of one field");
    };
    match (kind.as_str(), value) {
        ("input", CanonicalValue::Array(fields)) => fields
            .iter()
            .map(|field| match field {
                CanonicalValue::Text(field) => Ok(field.clone()),
                _ => refuse("text input path fields"),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(EffectKeyComponent::Input),
        ("const", CanonicalValue::Bytes(bytes)) => <[u8; 32]>::try_from(bytes.as_slice())
            .map(EffectKeyComponent::Constant)
            .or_else(|_| refuse("a 32-byte constant")),
        _ => refuse("an `input` path or a `const` of 32 bytes"),
    }
}
