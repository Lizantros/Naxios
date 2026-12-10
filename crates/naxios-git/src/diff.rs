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
pub struct FileDiff {
    pub path: String,
    pub additions: usize,
    pub deletions: usize,
    pub lines: Vec<DiffLine>,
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

    FileDiff {
        path: path.to_string(),
        additions,
        deletions,
        lines,
    }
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
    }
}
