//! One minimal manifest per Puppet construct that has tripped the embedded
//! parser. Every case here is valid Puppet 7/8 and must be accepted.

use regent::tester::puppet_eval::check_manifest_syntax;

const CASES: &[(&str, &str)] = &[
    (
        "lambda with leading-underscore param in class body",
        "class a (Array[String] $arr = []) {\n  $arr.each |$_e| {\n    notify { $_e: }\n  }\n}\n",
    ),
    (
        "empty() and negated empty()",
        "class a (Hash $h = {}) {\n  if !empty($h) { notify { 'x': } }\n  if empty($h) { notify { 'y': } }\n}\n",
    ),
    (
        "negated in-operator with parens",
        "class a (Hash $hash = {}, String $k = 'a') {\n  if !($k in $hash) { notify { 'x': } }\n}\n",
    ),
    (
        "fail() with mixed quotes and interpolation",
        "class a ($v = 'x') {\n  if $v == 'y' {\n    fail(\"bad value '${v}' for \\\"v\\\"\")\n  }\n}\n",
    ),
    (
        "Hash[String[1], String[1]] and Array[String[1]] params with defaults",
        "class a (\n  Hash[String[1], String[1]] $h = {},\n  Array[String[1]] $l = [],\n) {\n}\n",
    ),
    (
        "slash inside single-quoted string in regsubst",
        "class a ($p = '/var/lib/x/y') {\n  $r = regsubst($p, '^/var/lib/x/', '')\n  notify { $r: }\n}\n",
    ),
    (
        "if/else assigning the same variable in both branches",
        "class a ($b = true) {\n  if $b { $x = 1 } else { $x = 2 }\n  notify { \"${x}\": }\n}\n",
    ),
    (
        "regex after and",
        "class a ($s = 'k') {\n  if $s and $s =~ /PRIVATE KEY/ { notify { 'x': } }\n}\n",
    ),
    (
        "regex with anchors and classes after unless ... and",
        "class a ($e = 'x') {\n  unless $e =~ /\\A[A-Za-z0-9._-]+\\z/ and $e != 'y' { notify { 'x': } }\n}\n",
    ),
    (
        "regex containing an escaped slash",
        "class a ($s = 'x') {\n  if $s =~ /\\// { notify { 'x': } }\n}\n",
    ),
    (
        "nested selector with default branch",
        "class a ($h = {}, $k = 'a') {\n  $v = $h[$k] ? {\n    undef   => 'none',\n    default => $h[$k] ? { 'a' => 1, default => 2 },\n  }\n  notify { \"${v}\": }\n}\n",
    ),
    (
        "!~ operator",
        "class a ($s = 'x') {\n  if $s !~ /^y/ { notify { 'x': } }\n}\n",
    ),
    (
        "multi-title reference with namespaced variables",
        "class a::b {\n  file { '/x': require => File[$a::b::x, $a::b::y] }\n}\n",
    ),
    (
        "comment mentioning a namespace after an assignment",
        "class a ($e = true) {\n  $_ephemeral = $e\n  # owned by the per-app subdirs that a::config\n  include b\n}\n",
    ),
];

#[test]
fn valid_constructs_parse() {
    let failures: Vec<String> = CASES
        .iter()
        .filter_map(|(name, src)| {
            check_manifest_syntax(src)
                .err()
                .map(|e| format!("[{name}] {e}"))
        })
        .collect();
    assert!(
        failures.is_empty(),
        "parse failures:\n{}",
        failures.join("\n")
    );
}

/// Token offsets used to be `char` indices while `source_line_col` sliced the
/// source by *byte* offset, so every multi-byte character (an em dash in a
/// comment, say) above the real error shifted the report earlier. The error
/// then appeared to sit on an unrelated comment line.
#[test]
fn error_line_is_exact_with_multibyte_characters_above() {
    let mut src = String::new();
    for _ in 0..30 {
        src.push_str("# runner — owned tree — lives in per-app subdirs\n");
    }
    src.push_str("class foo {\n  $x = 1\n}\n\nclass bar inherits {\n}\n");
    let msg = check_manifest_syntax(&src).unwrap_err().to_string();
    let line: usize = msg.split(':').next().unwrap().parse().unwrap();
    let real = src
        .lines()
        .position(|l| l.contains("class bar inherits"))
        .unwrap()
        + 1;
    assert_eq!(
        line, real,
        "error must point at the offending line, got: {msg}"
    );
    assert!(msg.contains("class bar inherits"), "{msg}");
}

#[test]
fn unclosed_bracket_error_points_at_where_it_opened() {
    let src = "class a {\n  file { '/x':\n    require => File['/y'\n  }\n  notify { 'z': }\n}\n";
    let msg = check_manifest_syntax(src).unwrap_err().to_string();
    assert!(
        msg.starts_with("3:"),
        "must point at the unclosed `[` on line 3, got: {msg}"
    );
    assert!(msg.contains("unclosed `[`"), "{msg}");
}
