use super::Block;

pub fn render(blocks: &[Block]) -> String {
    let mut parts = Vec::new();
    for block in blocks {
        parts.push(match block {
            Block::Title(text) => format!("# {}", inline(text)),
            Block::Heading(text) => format!("## {}", inline(text)),
            Block::Finding { severity, title } => {
                format!("### [{}] {}", severity.as_str().to_uppercase(), inline(title))
            }
            Block::Label(text) => format!("**{}**", inline(text)),
            Block::Paragraph(text) => paragraphs(text),
            Block::Note(text) => format!("> {}", inline(text)),
            Block::Fields(fields) => fields
                .iter()
                .map(|(name, value)| format!("- **{}:** {}", inline(name), inline(value)))
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Table { header, rows } => table(header, rows),
            Block::Code(text) => code(text),
        });
    }
    parts.join("\n\n") + "\n"
}

/// Escapes everything Markdown or HTML could act on, so that agent-written text
/// cannot add links, remote images or markup to a report.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '|' | '~' | '!' | '$' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn inline(text: &str) -> String {
    escape(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn paragraphs(text: &str) -> String {
    text.lines().map(|line| line_start(&escape(line.trim()))).collect::<Vec<_>>().join("\n")
}

/// Keeps list items readable but stops a line from becoming a heading, rule or
/// indented code block.
fn line_start(line: &str) -> String {
    match line.chars().next() {
        Some('#' | '=' | '+') => format!("\\{line}"),
        Some('-') if !line.starts_with("- ") => format!("\\{line}"),
        _ => line.to_owned(),
    }
}

fn table(header: &[String], rows: &[Vec<String>]) -> String {
    let row =
        |cells: &[String]| format!("| {} |", cells.iter().map(|cell| inline(cell)).collect::<Vec<_>>().join(" | "));
    let rule = format!("|{}", " --- |".repeat(header.len()));
    [row(header), rule].into_iter().chain(rows.iter().map(|cells| row(cells))).collect::<Vec<_>>().join("\n")
}

/// The fence is longer than any run of backticks inside.
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}text\n{}\n{fence}", text.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untrusted_text_cannot_become_markup() {
        let text = render(&[
            Block::Paragraph("![x](http://evil/p.png)\n# Fake heading\n<img src=x>\n- a real list item".into()),
            Block::Table { header: vec!["A".into()], rows: vec![vec!["a | b\nc".into()]] },
        ]);
        assert!(text.contains(r"\!\[x\](http://evil/p.png)"), "{text}");
        assert!(text.contains("\\# Fake heading\n&lt;img src=x&gt;\n- a real list item"), "{text}");
        assert!(text.contains(r"| a \| b c |"), "{text}");
    }

    #[test]
    fn code_cannot_close_its_own_fence() {
        assert_eq!(code("a\n````\nb\n"), "`````text\na\n````\nb\n`````");
    }
}
