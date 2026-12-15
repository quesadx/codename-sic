//! The math form's symbol and structure gallery, and the snippet edits it makes.
//!
//! A snippet's empty `{}` groups are its slots: inserting one wraps the selection in
//! the first slot (or puts the caret there), and Tab walks to the next empty slot.
//! shortcut: slots are found by scanning for `{}`, upgrade if a snippet needs a
//! different placeholder.

use std::ops::Range;

/// One gallery tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Category {
    #[default]
    Structures,
    Greek,
    Operators,
    Relations,
    Arrows,
    Accents,
}

impl Category {
    pub(super) const ALL: [Category; 6] = [
        Category::Structures,
        Category::Greek,
        Category::Operators,
        Category::Relations,
        Category::Arrows,
        Category::Accents,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Category::Structures => "Structures",
            Category::Greek => "Greek",
            Category::Operators => "Operators",
            Category::Relations => "Relations",
            Category::Arrows => "Arrows",
            Category::Accents => "Accents and fonts",
        }
    }

    pub(super) fn items(self) -> &'static [Item] {
        match self {
            Category::Structures => STRUCTURES,
            Category::Greek => GREEK,
            Category::Operators => OPERATORS,
            Category::Relations => RELATIONS,
            Category::Arrows => ARROWS,
            Category::Accents => ACCENTS,
        }
    }
}

/// A gallery button: its name (tooltip and accessible label), the glyph it shows
/// when it is a plain symbol, and the LaTeX it inserts.
#[derive(Debug)]
pub(super) struct Item {
    pub name: &'static str,
    pub glyph: &'static str,
    pub latex: &'static str,
}

impl Item {
    /// Structures carry slots and show their own typeset face instead of a glyph.
    pub(super) fn has_slots(&self) -> bool {
        self.latex.contains("{}")
    }

    /// The LaTeX for the button's face: every slot drawn as an empty box.
    pub(super) fn face(&self) -> String {
        // `\text` takes text, not math, so its face shows a word.
        self.latex
            .replace(r"\text{}", r"\text{abc}")
            .replace("{}", r"{\square}")
    }
}

const fn item(name: &'static str, glyph: &'static str, latex: &'static str) -> Item {
    Item { name, glyph, latex }
}

const STRUCTURES: &[Item] = &[
    item("Fraction", "", r"\frac{}{}"),
    item("Square root", "", r"\sqrt{}"),
    item("Nth root", "", r"\sqrt[{}]{}"),
    item("Superscript", "", "{}^{}"),
    item("Subscript", "", "{}_{}"),
    item("Subscript and superscript", "", "{}_{}^{}"),
    item("Sum", "", r"\sum_{}^{}"),
    item("Product", "", r"\prod_{}^{}"),
    item("Integral", "", r"\int_{}^{}"),
    item("Limit", "", r"\lim_{{} \to {}}"),
    item("Binomial", "", r"\binom{}{}"),
    item("Parentheses", "", r"\left( {} \right)"),
    item("Brackets", "", r"\left[ {} \right]"),
    item("Braces", "", r"\left\{ {} \right\}"),
    item("Absolute value", "", r"\left| {} \right|"),
    item(
        "Matrix 2×2",
        "",
        "\\begin{pmatrix}\n{} & {} \\\\\n{} & {}\n\\end{pmatrix}",
    ),
    item(
        "Matrix 3×3",
        "",
        "\\begin{pmatrix}\n{} & {} & {} \\\\\n{} & {} & {} \\\\\n{} & {} & {}\n\\end{pmatrix}",
    ),
    item(
        "Cases",
        "",
        "\\begin{cases}\n{} & \\text{if } {} \\\\\n{} & \\text{otherwise}\n\\end{cases}",
    ),
    item(
        "Aligned equations",
        "",
        "\\begin{aligned}\n{} &= {} \\\\\n&= {}\n\\end{aligned}",
    ),
];

const GREEK: &[Item] = &[
    item("alpha", "α", r"\alpha"),
    item("beta", "β", r"\beta"),
    item("gamma", "γ", r"\gamma"),
    item("delta", "δ", r"\delta"),
    item("epsilon", "ϵ", r"\epsilon"),
    item("varepsilon", "ε", r"\varepsilon"),
    item("zeta", "ζ", r"\zeta"),
    item("eta", "η", r"\eta"),
    item("theta", "θ", r"\theta"),
    item("vartheta", "ϑ", r"\vartheta"),
    item("iota", "ι", r"\iota"),
    item("kappa", "κ", r"\kappa"),
    item("lambda", "λ", r"\lambda"),
    item("mu", "μ", r"\mu"),
    item("nu", "ν", r"\nu"),
    item("xi", "ξ", r"\xi"),
    item("pi", "π", r"\pi"),
    item("rho", "ρ", r"\rho"),
    item("sigma", "σ", r"\sigma"),
    item("tau", "τ", r"\tau"),
    item("upsilon", "υ", r"\upsilon"),
    item("phi", "ϕ", r"\phi"),
    item("varphi", "φ", r"\varphi"),
    item("chi", "χ", r"\chi"),
    item("psi", "ψ", r"\psi"),
    item("omega", "ω", r"\omega"),
    item("Gamma", "Γ", r"\Gamma"),
    item("Delta", "Δ", r"\Delta"),
    item("Theta", "Θ", r"\Theta"),
    item("Lambda", "Λ", r"\Lambda"),
    item("Xi", "Ξ", r"\Xi"),
    item("Pi", "Π", r"\Pi"),
    item("Sigma", "Σ", r"\Sigma"),
    item("Phi", "Φ", r"\Phi"),
    item("Psi", "Ψ", r"\Psi"),
    item("Omega", "Ω", r"\Omega"),
];

const OPERATORS: &[Item] = &[
    item("Plus or minus", "±", r"\pm"),
    item("Minus or plus", "∓", r"\mp"),
    item("Times", "×", r"\times"),
    item("Divide", "÷", r"\div"),
    item("Dot", "·", r"\cdot"),
    item("Compose", "∘", r"\circ"),
    item("Asterisk", "∗", r"\ast"),
    item("Direct sum", "⊕", r"\oplus"),
    item("Tensor product", "⊗", r"\otimes"),
    item("Union", "∪", r"\cup"),
    item("Intersection", "∩", r"\cap"),
    item("Set minus", "∖", r"\setminus"),
    item("And", "∧", r"\wedge"),
    item("Or", "∨", r"\vee"),
    item("Not", "¬", r"\neg"),
    item("Partial", "∂", r"\partial"),
    item("Nabla", "∇", r"\nabla"),
    item("Infinity", "∞", r"\infty"),
    item("Empty set", "∅", r"\emptyset"),
    item("For all", "∀", r"\forall"),
    item("Exists", "∃", r"\exists"),
    item("Low dots", "…", r"\ldots"),
    item("Centred dots", "⋯", r"\cdots"),
    item("Vertical dots", "⋮", r"\vdots"),
    item("Diagonal dots", "⋱", r"\ddots"),
];

const RELATIONS: &[Item] = &[
    item("Not equal", "≠", r"\neq"),
    item("Less or equal", "≤", r"\leq"),
    item("Greater or equal", "≥", r"\geq"),
    item("Much less", "≪", r"\ll"),
    item("Much greater", "≫", r"\gg"),
    item("Approximately", "≈", r"\approx"),
    item("Equivalent", "≡", r"\equiv"),
    item("Similar", "∼", r"\sim"),
    item("Similar or equal", "≃", r"\simeq"),
    item("Congruent", "≅", r"\cong"),
    item("Proportional", "∝", r"\propto"),
    item("Element of", "∈", r"\in"),
    item("Not element of", "∉", r"\notin"),
    item("Subset", "⊂", r"\subset"),
    item("Subset or equal", "⊆", r"\subseteq"),
    item("Superset", "⊃", r"\supset"),
    item("Superset or equal", "⊇", r"\supseteq"),
    item("Divides", "∣", r"\mid"),
    item("Parallel", "∥", r"\parallel"),
    item("Perpendicular", "⊥", r"\perp"),
];

const ARROWS: &[Item] = &[
    item("To", "→", r"\to"),
    item("Left arrow", "←", r"\leftarrow"),
    item("Left-right arrow", "↔", r"\leftrightarrow"),
    item("Long right arrow", "⟶", r"\longrightarrow"),
    item("Maps to", "↦", r"\mapsto"),
    item("Implies", "⇒", r"\Rightarrow"),
    item("Implied by", "⇐", r"\Leftarrow"),
    item("If and only if", "⇔", r"\Leftrightarrow"),
    item("Up arrow", "↑", r"\uparrow"),
    item("Down arrow", "↓", r"\downarrow"),
    item("Hook right arrow", "↪", r"\hookrightarrow"),
    item("Right harpoon", "⇀", r"\rightharpoonup"),
];

const ACCENTS: &[Item] = &[
    item("Hat", "", r"\hat{}"),
    item("Bar", "", r"\bar{}"),
    item("Vector", "", r"\vec{}"),
    item("Dot", "", r"\dot{}"),
    item("Double dot", "", r"\ddot{}"),
    item("Tilde", "", r"\tilde{}"),
    item("Overline", "", r"\overline{}"),
    item("Underline", "", r"\underline{}"),
    item("Blackboard bold", "", r"\mathbb{}"),
    item("Calligraphic", "", r"\mathcal{}"),
    item("Bold", "", r"\mathbf{}"),
    item("Upright", "", r"\mathrm{}"),
    item("Text", "", r"\text{}"),
];

/// Insert `latex` over `selection` in `text`: the new text and the caret.
///
/// A snippet with slots takes the selection into its first slot and seats the
/// caret in the next empty one (or after the snippet); without a selection the
/// caret goes into the first slot. A plain control word (`\alpha`) gets a space
/// when a letter follows, so it cannot merge into a longer, unknown command.
pub(super) fn apply_snippet(text: &str, selection: Range<usize>, latex: &str) -> (String, usize) {
    let start = selection.start.min(text.len());
    let end = selection.end.clamp(start, text.len());
    let selected = &text[start..end];
    let (inserted, caret_in) = match latex.find("{}") {
        Some(first) => {
            let filled = format!("{}{{{selected}}}{}", &latex[..first], &latex[first + 2..]);
            let after_first = first + selected.len() + 2;
            let caret = if selected.is_empty() {
                first + 1
            } else {
                filled[after_first..]
                    .find("{}")
                    .map_or(filled.len(), |next| after_first + next + 1)
            };
            (filled, caret)
        }
        None => {
            let word =
                latex.starts_with('\\') && latex[1..].chars().all(|ch| ch.is_ascii_alphabetic());
            let letter_follows = text[end..].starts_with(|ch: char| ch.is_ascii_alphabetic());
            let spaced = if word && letter_follows {
                format!("{latex} ")
            } else {
                latex.to_owned()
            };
            let caret = spaced.len();
            (spaced, caret)
        }
    };
    let mut out = String::with_capacity(text.len() + inserted.len());
    out.push_str(&text[..start]);
    out.push_str(&inserted);
    out.push_str(&text[end..]);
    (out, start + caret_in)
}

/// Where Tab sends the caret: into the next empty `{}` after it, else past the
/// closing braces right after it. `None` leaves Tab to the input.
pub(super) fn next_slot(text: &str, caret: usize) -> Option<usize> {
    let caret = caret.min(text.len());
    let rest = text.get(caret..)?;
    if let Some(found) = rest.find("{}") {
        return Some(caret + found + 1);
    }
    let braces = rest.bytes().take_while(|&byte| byte == b'}').count();
    (braces > 0).then_some(caret + braces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_seats_the_caret_in_the_numerator_and_tab_walks_out() {
        let (text, caret) = apply_snippet("", 0..0, r"\frac{}{}");
        assert_eq!(text, r"\frac{}{}");
        assert_eq!(caret, 6);
        let text = r"\frac{a}{}";
        let caret = next_slot(text, 7).expect("a value");
        assert_eq!(caret, 9, "Tab goes to the denominator");
        let text = r"\frac{a}{b}";
        assert_eq!(
            next_slot(text, 10),
            Some(11),
            "Tab again leaves the fraction"
        );
        assert_eq!(
            next_slot(text, 11),
            None,
            "nothing left: Tab is the input's"
        );
    }

    #[test]
    fn a_selection_is_wrapped_by_the_first_slot() {
        let (text, caret) = apply_snippet("x+y", 0..3, r"\sqrt{}");
        assert_eq!((text.as_str(), caret), (r"\sqrt{x+y}", 10));
        let (text, caret) = apply_snippet("a = x+y", 4..7, r"\frac{}{}");
        assert_eq!(text, r"a = \frac{x+y}{}");
        assert_eq!(caret, 15, "the caret goes to the denominator");
    }

    #[test]
    fn symbols_replace_the_selection_and_keep_apart_from_letters() {
        assert_eq!(
            apply_snippet("x", 1..1, r"\alpha"),
            (r"x\alpha".to_owned(), 7)
        );
        assert_eq!(
            apply_snippet("x", 0..0, r"\alpha"),
            (r"\alpha x".to_owned(), 7)
        );
        assert_eq!(
            apply_snippet("a+b", 1..2, r"\pm"),
            (r"a\pm b".to_owned(), 5)
        );
        assert_eq!(apply_snippet("", 0..0, "≠"), ("≠".to_owned(), 3));
    }

    #[test]
    fn slots_skip_filled_groups_and_tolerate_odd_carets() {
        let text = "\\begin{pmatrix}\n{a} & {} \\\\\n{} & {}\n\\end{pmatrix}";
        let first = next_slot(text, 18).expect("a value");
        assert_eq!(&text[first - 1..first + 1], "{}");
        assert_eq!(next_slot("", 0), None);
        assert_eq!(next_slot("ab", 99), None);
    }

    #[test]
    fn every_item_has_a_name_and_structures_have_slots() {
        for category in Category::ALL {
            assert!(!category.items().is_empty(), "{category:?}");
            for item in category.items() {
                assert!(!item.name.is_empty());
                assert!(item.has_slots() || !item.glyph.is_empty(), "{}", item.name);
            }
        }
        assert!(Category::Structures.items().iter().all(Item::has_slots));
    }
}
