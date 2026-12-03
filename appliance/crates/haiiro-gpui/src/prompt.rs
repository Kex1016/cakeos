//! PromptLine: the fake shell prompt that introduces a section.

use gpui::{App, SharedString, Window, div, prelude::*};

use crate::{
    text::{Seg, cells, rich, seg},
    tokens::Ink,
};

/// PromptLine: `@ ~/path » command args`, each part in its own ink.
///
/// ```ignore
/// PromptLine::new().at().path("~/attic").arrow().cmd("status").arg("--all")
/// ```
///
/// The parts are joined with single spaces. The inks are fixed: `@` love, the path foam, `»`
/// rose, the command gold, files and arguments iris.
#[derive(IntoElement, Clone, Debug, Default)]
pub struct PromptLine {
    segs: Vec<Seg>,
}

impl PromptLine {
    /// An empty prompt.
    pub fn new() -> Self {
        Self::default()
    }

    /// The usual prompt in one call: `@ <path> » <cmd>`.
    pub fn shell(path: impl Into<SharedString>, cmd: impl Into<SharedString>) -> Self {
        Self::new().at().path(path).arrow().cmd(cmd)
    }

    fn push(mut self, text: impl Into<SharedString>, ink: Ink) -> Self {
        self.segs.push(seg(text, ink));
        self
    }

    /// The `@`, in love.
    pub fn at(self) -> Self {
        self.push("@", Ink::Love)
    }

    /// A path or who is asking, in foam.
    pub fn path(self, path: impl Into<SharedString>) -> Self {
        self.push(path, Ink::Foam)
    }

    /// The `»` arrow, in rose.
    pub fn arrow(self) -> Self {
        self.push("»", Ink::Rose)
    }

    /// The command, in gold.
    pub fn cmd(self, cmd: impl Into<SharedString>) -> Self {
        self.push(cmd, Ink::Gold)
    }

    /// A file, script or argument, in iris.
    pub fn arg(self, arg: impl Into<SharedString>) -> Self {
        self.push(arg, Ink::Iris)
    }

    /// Plain words, in text colour.
    pub fn plain(self, words: impl Into<SharedString>) -> Self {
        self.push(words, Ink::Text)
    }

    /// The parts with the spaces between them, for a caller that lays the line out itself
    /// (a window label).
    pub fn segments(&self) -> Vec<Seg> {
        let mut out = Vec::with_capacity(self.segs.len() * 2);
        for (index, part) in self.segs.iter().enumerate() {
            if index > 0 {
                out.push(seg(" ", Ink::Text));
            }
            out.push(part.clone());
        }
        out
    }

    /// How many cells the line takes.
    pub fn cells(&self) -> usize {
        self.segs
            .iter()
            .map(|part| cells(&part.text))
            .sum::<usize>()
            + self.segs.len().saturating_sub(1)
    }
}

impl RenderOnce for PromptLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .child(rich(self.segments()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_joined_with_spaces() {
        let line = PromptLine::shell("~/attic", "status");
        let joined: String = line.segments().iter().map(|s| s.text.to_string()).collect();
        assert_eq!(joined, "@ ~/attic » status");
        assert_eq!(line.cells(), 18);
    }
}
