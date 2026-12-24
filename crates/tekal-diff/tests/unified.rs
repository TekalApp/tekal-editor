//! unified diff 输出测试。

use tekal_diff::{diff_lines, to_unified_diff, DiffOptions};

/// 解析 unified diff 的块头，返回（左侧起始行，右侧起始行，左侧行数，右侧行数）。
fn parse_hunk_header(header: &str) -> (usize, usize, usize, usize) {
    let body = header.strip_prefix("@@ -").expect("块头格式错误");
    let (left, right) = body.split_once(" +").expect("块头格式错误");
    let right = right.trim_end_matches(" @@");
    let (left_start, left_count) = left.split_once(',').expect("块头格式错误");
    let (right_start, right_count) = right.split_once(',').expect("块头格式错误");
    (
        left_start.parse().expect("行号非法"),
        right_start.parse().expect("行号非法"),
        left_count.parse().expect("行数非法"),
        right_count.parse().expect("行数非法"),
    )
}

/// 测试专用的 unified diff 应用器：把补丁应用到左侧内容，得到右侧内容。
fn apply_unified(left: &[&str], patch: &str) -> Vec<String> {
    let lines: Vec<&str> = patch.lines().collect();
    let mut index = 0usize;
    assert!(lines[index].starts_with("--- "), "缺少旧文件头");
    index += 1;
    assert!(lines[index].starts_with("+++ "), "缺少新文件头");
    index += 1;

    let mut result: Vec<String> = Vec::new();
    let mut li = 0usize;
    while index < lines.len() {
        let header = lines[index];
        if !header.starts_with("@@") {
            index += 1;
            continue;
        }
        let (left_start, _right_start, left_count, _right_count) = parse_hunk_header(header);
        // 块之前的左侧行：计数大于 0 时块首行之前有 start-1 行，否则有 start 行。
        let preceding = if left_count > 0 {
            left_start - 1
        } else {
            left_start
        };
        while li < preceding {
            result.push(left[li].to_string());
            li += 1;
        }
        index += 1;
        let mut consumed = 0usize;
        while index < lines.len() && !lines[index].starts_with("@@") {
            let line = lines[index];
            let (tag, text) = line.split_at(1);
            match tag {
                " " => {
                    assert_eq!(left[li], text, "上下文行与原文不一致");
                    result.push(text.to_string());
                    li += 1;
                    consumed += 1;
                }
                "-" => {
                    assert_eq!(left[li], text, "删除行与原文不一致");
                    li += 1;
                    consumed += 1;
                }
                "+" => result.push(text.to_string()),
                _ => {}
            }
            index += 1;
        }
        assert_eq!(consumed, left_count, "块内左侧行数与块头不一致");
    }
    while li < left.len() {
        result.push(left[li].to_string());
        li += 1;
    }
    result
}

#[test]
fn emits_standard_headers_and_hunk_shape() {
    let left = vec!["alpha", "beta", "gamma"];
    let right = vec!["alpha", "BETA", "gamma"];
    let ops = diff_lines(&left, &right, DiffOptions::default());
    let patch = to_unified_diff("left.txt", &left, "right.txt", &right, &ops, 3);
    let lines: Vec<&str> = patch.lines().collect();
    assert_eq!(lines[0], "--- a/left.txt");
    assert_eq!(lines[1], "+++ b/right.txt");
    assert!(lines[2].starts_with("@@ -"), "块头格式错误: {}", lines[2]);
    assert!(lines[2].ends_with(" @@"), "块头格式错误: {}", lines[2]);
    // 块头形状：@@ -起始,行数 +起始,行数 @@
    let (left_start, right_start, left_count, right_count) = parse_hunk_header(lines[2]);
    assert_eq!(left_start, 1);
    assert_eq!(left_count, 3);
    assert_eq!(right_start, 1);
    assert_eq!(right_count, 3);
    assert_eq!(lines[3], " alpha");
    assert_eq!(lines[4], "-beta");
    assert_eq!(lines[5], "+BETA");
    assert_eq!(lines[6], " gamma");
}

#[test]
fn unified_diff_round_trips() {
    let cases: Vec<(Vec<&str>, Vec<&str>)> = vec![
        (vec!["a", "b", "c"], vec!["a", "b", "c"]),
        (vec!["a", "b", "c"], vec!["a", "x", "c"]),
        (vec!["a", "b", "c"], vec!["a", "b", "c", "d"]),
        (vec!["a", "b", "c"], vec!["a", "c"]),
        (vec![], vec!["a", "b"]),
        (vec!["a", "b"], vec![]),
        (
            vec!["1", "2", "3", "4", "5", "6", "7", "8"],
            vec!["1", "2", "3", "x", "5", "6", "y", "8"],
        ),
    ];
    for (left, right) in cases {
        let ops = diff_lines(&left, &right, DiffOptions::default());
        for context in [0usize, 1, 3] {
            let patch = to_unified_diff("left.txt", &left, "right.txt", &right, &ops, context);
            let applied = apply_unified(&left, &patch);
            assert_eq!(applied, right, "补丁回环失败:\n{patch}");
        }
    }
}

#[test]
fn unified_diff_uses_lf_line_endings() {
    let left = vec!["a", "b"];
    let right = vec!["a", "c"];
    let ops = diff_lines(&left, &right, DiffOptions::default());
    let patch = to_unified_diff("left.txt", &left, "right.txt", &right, &ops, 1);
    assert!(!patch.contains('\r'), "输出不应包含 CR");
    assert!(patch.ends_with('\n'), "输出应以换行结束");
}

#[test]
fn huge_context_does_not_overflow() {
    let left = vec!["alpha", "beta", "gamma"];
    let right = vec!["alpha", "BETA", "gamma"];
    let ops = diff_lines(&left, &right, DiffOptions::default());

    for context in [usize::MAX, usize::MAX / 2] {
        let patch = to_unified_diff("left.txt", &left, "right.txt", &right, &ops, context);
        assert_eq!(apply_unified(&left, &patch), right, "上下文溢出: {context}");
    }
}

#[test]
fn unified_diff_applies_with_git() {
    let git = std::process::Command::new("git").arg("--version").output();
    if git.is_err() {
        eprintln!("跳过：当前环境没有 git");
        return;
    }
    let dir = std::env::temp_dir().join(format!("tekal-diff-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("创建临时目录失败");

    let left = vec!["alpha", "beta", "gamma", "delta"];
    let right = vec!["alpha", "beta2", "gamma", "epsilon", "delta"];
    let ops = diff_lines(&left, &right, DiffOptions::default());
    // git apply 以新文件名为补丁目标，因此两侧使用同一个文件名。
    let patch = to_unified_diff("file.txt", &left, "file.txt", &right, &ops, 3);
    std::fs::write(dir.join("file.txt"), format!("{}\n", left.join("\n"))).expect("写文件失败");
    std::fs::write(dir.join("patch.diff"), &patch).expect("写补丁失败");

    let output = std::process::Command::new("git")
        .arg("apply")
        .arg("patch.diff")
        .current_dir(&dir)
        .output()
        .expect("执行 git apply 失败");
    assert!(
        output.status.success(),
        "git apply 失败: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let patched = std::fs::read_to_string(dir.join("file.txt")).expect("读取文件失败");
    assert_eq!(patched, format!("{}\n", right.join("\n")));
    let _ = std::fs::remove_dir_all(&dir);
}
