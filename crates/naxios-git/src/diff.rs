use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Addition,
    Deletion,
    HunkHeader,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffLine {
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub kind: DiffLineKind,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CodeBlock {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub start_line: u32,
    pub end_line: u32,
    pub additions: usize,
    pub deletions: usize,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub additions: usize,
    pub deletions: usize,
    pub lines: Vec<DiffLine>,
    #[serde(default)]
    pub blocks: Vec<CodeBlock>,
}

impl FileDiff {
    pub fn empty(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            additions: 0,
            deletions: 0,
            lines: Vec::new(),
            blocks: Vec::new(),
        }
    }
}

pub fn parse_unified_diff(path: &str, raw: &str) -> FileDiff {
    let mut lines = Vec::new();
    let mut additions = 0usize;
    let mut deletions = 0usize;
    let mut old_num: u32 = 0;
    let mut new_num: u32 = 0;

    for line in raw.lines() {
        if line.starts_with("diff --git")
            || line.starts_with("index ")
            || line.starts_with("--- ")
            || line.starts_with("+++ ")
            || line.starts_with("new file mode")
            || line.starts_with("deleted file mode")
        {
            continue;
        }

        if line.starts_with("@@") {
            let (o, n) = parse_hunk_header(line);
            old_num = o;
            new_num = n;
            lines.push(DiffLine {
                old_line: None,
                new_line: None,
                kind: DiffLineKind::HunkHeader,
                content: line.to_string(),
            });
            continue;
        }

        if let Some(rest) = line.strip_prefix('+') {
            additions += 1;
            lines.push(DiffLine {
                old_line: None,
                new_line: Some(new_num),
                kind: DiffLineKind::Addition,
                content: rest.to_string(),
            });
            new_num += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            deletions += 1;
            lines.push(DiffLine {
                old_line: Some(old_num),
                new_line: None,
                kind: DiffLineKind::Deletion,
                content: rest.to_string(),
            });
            old_num += 1;
        } else if let Some(rest) = line.strip_prefix(' ') {
            lines.push(DiffLine {
                old_line: Some(old_num),
                new_line: Some(new_num),
                kind: DiffLineKind::Context,
                content: rest.to_string(),
            });
            old_num += 1;
            new_num += 1;
        }
    }

    let blocks = build_code_blocks(&lines);

    FileDiff {
        path: path.to_string(),
        additions,
        deletions,
        lines,
        blocks,
    }
}

pub fn build_code_blocks(lines: &[DiffLine]) -> Vec<CodeBlock> {
    let mut blocks = Vec::new();
    let mut current: Vec<DiffLine> = Vec::new();
    let mut current_hunk_ctx: Option<String> = None;

    let flush = |buf: &mut Vec<DiffLine>,
                 hunk_ctx: &Option<String>,
                 out: &mut Vec<CodeBlock>| {
        // Trim leading/trailing pure-blank context/addition lines if there are other lines,
        // but keep every changed line inside the block so nothing is lost.
        let has_change = buf
            .iter()
            .any(|l| matches!(l.kind, DiffLineKind::Addition | DiffLineKind::Deletion));
        if !has_change {
            buf.clear();
            return;
        }
        let idx = out.len();
        let additions = buf
            .iter()
            .filter(|l| l.kind == DiffLineKind::Addition)
            .count();
        let deletions = buf
            .iter()
            .filter(|l| l.kind == DiffLineKind::Deletion)
            .count();
        let start_line = buf
            .iter()
            .filter_map(|l| l.new_line.or(l.old_line))
            .min()
            .unwrap_or(1);
        let end_line = buf
            .iter()
            .filter_map(|l| l.new_line.or(l.old_line))
            .max()
            .unwrap_or(start_line);
        let (kind, label) = detect_block_label(buf, hunk_ctx.as_deref(), idx + 1, start_line, end_line);
        out.push(CodeBlock {
            id: format!("blk-{idx}"),
            label,
            kind,
            start_line,
            end_line,
            additions,
            deletions,
            lines: std::mem::take(buf),
        });
    };

    for line in lines {
        if line.kind == DiffLineKind::HunkHeader {
            flush(&mut current, &current_hunk_ctx, &mut blocks);
            // Extract optional git function context after second "@@"
            current_hunk_ctx = line
                .content
                .split("@@")
                .nth(2)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            continue;
        }

        let trimmed = line.content.trim();
        let current_has_non_empty = current.iter().any(|l| !l.content.trim().is_empty());

        // Split on blank line boundary when we already accumulated a non-empty changed block
        if trimmed.is_empty() && current_has_non_empty {
            let current_has_change = current
                .iter()
                .any(|l| matches!(l.kind, DiffLineKind::Addition | DiffLineKind::Deletion));
            if current_has_change {
                flush(&mut current, &current_hunk_ctx, &mut blocks);
                // Keep the blank line as part of the next block if it's an Addition/Deletion
                if matches!(line.kind, DiffLineKind::Addition | DiffLineKind::Deletion) {
                    current.push(line.clone());
                }
                continue;
            }
        }

        // Split on a new top-level function / HTML block / heading boundary
        if current_has_non_empty && is_block_boundary(trimmed) {
            let current_has_change = current
                .iter()
                .any(|l| matches!(l.kind, DiffLineKind::Addition | DiffLineKind::Deletion));
            if current_has_change {
                flush(&mut current, &current_hunk_ctx, &mut blocks);
            }
        }

        current.push(line.clone());
    }

    flush(&mut current, &current_hunk_ctx, &mut blocks);
    blocks
}

fn is_block_boundary(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    // Functions / classes / components in Rust, JS/TS, Python, Go, C-like
    let fn_prefixes = [
        "fn ",
        "pub fn ",
        "pub async fn ",
        "async fn ",
        "impl ",
        "struct ",
        "enum ",
        "function ",
        "async function ",
        "export function ",
        "export async function ",
        "export default function ",
        "export const ",
        "class ",
        "export class ",
        "def ",
        "async def ",
        "func ",
    ];
    if fn_prefixes.iter().any(|p| trimmed.starts_with(p)) {
        return true;
    }
    // HTML semantic/paragraph blocks
    let html_tags = [
        "<header",
        "<nav",
        "<main",
        "<section",
        "<article",
        "<aside",
        "<footer",
        "<form",
        "<div",
        "<p>",
        "<p ",
        "<h1",
        "<h2",
        "<h3",
        "<script",
        "<style",
    ];
    html_tags.iter().any(|t| lower.starts_with(t))
}

fn detect_block_label(
    lines: &[DiffLine],
    hunk_ctx: Option<&str>,
    index: usize,
    start: u32,
    end: u32,
) -> (String, String) {
    for l in lines {
        if !matches!(l.kind, DiffLineKind::Addition | DiffLineKind::Deletion) {
            continue;
        }
        let t = l.content.trim();
        if t.is_empty() {
            continue;
        }
        let lower = t.to_ascii_lowercase();
        if t.starts_with("fn ")
            || t.starts_with("pub fn ")
            || t.starts_with("async fn ")
            || t.starts_with("pub async fn ")
            || t.starts_with("function ")
            || t.starts_with("export function ")
            || t.starts_with("export const ")
            || t.starts_with("class ")
            || t.starts_with("def ")
            || t.starts_with("func ")
        {
            let short: String = t.chars().take(48).collect();
            return ("function".into(), short);
        }
        if lower.starts_with('<') && !lower.starts_with("</") && !lower.starts_with("<!") {
            let short: String = t.chars().take(48).collect();
            return ("html".into(), short);
        }
    }
    if let Some(ctx) = hunk_ctx {
        let short: String = ctx.chars().take(48).collect();
        return ("function".into(), short);
    }
    if let Some(first) = lines
        .iter()
        .find(|l| matches!(l.kind, DiffLineKind::Addition | DiffLineKind::Deletion) && !l.content.trim().is_empty())
    {
        let short: String = first.content.trim().chars().take(44).collect();
        return ("paragraph".into(), short);
    }
    ("hunk".into(), format!("Block #{index} (L{start}–L{end})"))
}

fn parse_hunk_header(header: &str) -> (u32, u32) {
    // Example: @@ -24,3 +24,9 @@
    let mut old_start = 1u32;
    let mut new_start = 1u32;
    for part in header.split_whitespace() {
        if let Some(rest) = part.strip_prefix('-') {
            if let Some(num) = rest.split(',').next() {
                if let Ok(v) = num.parse::<u32>() {
                    old_start = v;
                }
            }
        } else if let Some(rest) = part.strip_prefix('+') {
            if let Some(num) = rest.split(',').next() {
                if let Ok(v) = num.parse::<u32>() {
                    new_start = v;
                }
            }
        }
    }
    (old_start, new_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hunk_and_counts_additions() {
        let raw = "\
diff --git a/src/prices.js b/src/prices.js
--- a/src/prices.js
+++ b/src/prices.js
@@ -24,3 +24,5 @@
 const prices = ref([]);
+const loading = ref(false);
+return { prices, loading };
";
        let diff = parse_unified_diff("src/prices.js", raw);
        assert_eq!(diff.additions, 2);
        assert_eq!(diff.deletions, 0);
        assert_eq!(diff.lines.len(), 4);
        assert_eq!(diff.lines[0].kind, DiffLineKind::HunkHeader);
        assert_eq!(diff.lines[2].new_line, Some(25));
        assert_eq!(diff.blocks.len(), 1);
    }

    #[test]
    fn splits_html_paragraphs_and_functions_into_selectable_blocks() {
        let raw = "\
@@ -0,0 +1,11 @@
+<header>
+  <h1>Naxios</h1>
+</header>
+
+<p>First paragraph for task A</p>
+
+<p>Second paragraph for task B</p>
+<script>
+function hello() {
+  return 42;
+}
+</script>
";
        let diff = parse_unified_diff("index.html", raw);
        assert!(diff.blocks.len() >= 4, "expected >=4 blocks, got {}", diff.blocks.len());
        assert_eq!(diff.blocks[0].kind, "html");
        assert!(diff.blocks[0].label.contains("<header>"));
        assert!(diff.blocks.iter().any(|b| b.label.contains("First paragraph")));
        assert!(diff.blocks.iter().any(|b| b.label.contains("Second paragraph")));
    }
}
