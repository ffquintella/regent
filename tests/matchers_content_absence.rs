//! Content / absence / error matchers of the embedded spec runner, driven
//! end-to-end through a module with a real EPP template.

use regent::tester::{ArtichokeTestRunner, TestStatus};
use regent::{TestConfig, TestType};
use std::fs;

type Case = (String, TestStatus, Option<String>);

fn run(manifest: &str, template: &str, spec: &str) -> Vec<Case> {
    let module = tempfile::tempdir().unwrap();
    fs::create_dir_all(module.path().join("manifests")).unwrap();
    fs::create_dir_all(module.path().join("templates")).unwrap();
    fs::create_dir_all(module.path().join("spec/classes")).unwrap();
    fs::write(
        module.path().join("metadata.json"),
        r#"{ "name": "acme-demo", "version": "0.1.0" }"#,
    )
    .unwrap();
    fs::write(module.path().join("manifests/init.pp"), manifest).unwrap();
    fs::write(module.path().join("templates/app.env.epp"), template).unwrap();
    fs::write(module.path().join("spec/classes/demo_spec.rb"), spec).unwrap();
    let config = TestConfig::new(module.path(), TestType::Unit)
        .with_pattern(Some("spec/classes/demo_spec.rb".to_string()));
    let results = ArtichokeTestRunner::new(&config).run_unit_tests().unwrap();
    results
        .test_cases
        .iter()
        .map(|c| (c.name.clone(), c.status.clone(), c.message.clone()))
        .collect()
}

fn assert_all_pass(cases: &[Case]) {
    let bad: Vec<_> = cases
        .iter()
        .filter(|(_, s, _)| *s != TestStatus::Passed)
        .collect();
    assert!(
        !cases.is_empty() && bad.is_empty(),
        "failing cases: {bad:#?}"
    );
}

const MANIFEST: &str = r#"
class demo (
  Optional[String]  $ttl     = '30d',
  Optional[Integer] $max     = 60,
  Boolean           $cleanup = false,
  Array[String]     $envs    = ['A=1', 'B=2'],
  Boolean           $guard   = false,
) {
  if $guard and !$cleanup {
    fail("demo: guard needs cleanup, got '${ttl}'")
  }
  file { '/etc/demo.env':
    ensure  => file,
    content => epp('demo/app.env.epp', {
      'ttl'  => $ttl,
      'max'  => $max,
      'envs' => $envs,
    }),
  }
  if $cleanup {
    exec { 'prune':
      command => '/usr/bin/prune',
      onlyif  => ['/usr/bin/test -d /a', '/usr/bin/test -d /b'],
    }
    file { '/etc/gone': ensure => absent }
  }
  notify { 'after': require => File['/etc/demo.env'] }
}
"#;

const TEMPLATE: &str =
    "<%- | Optional[String] $ttl, Optional[Integer] $max, Array[String] $envs | -%>
# header
<% if $ttl =~ NotUndef { -%>
TTL=<%= $ttl %>
MAX=<%= $max %>
<% } -%>
<% $envs.each |$e| { -%>
ENV_<%= $e %>
<% } -%>
  <%- if $max > 10 { -%>
BIG=yes
  <%- } -%>
# footer
";

#[test]
fn with_content_regex_on_epp_conditionals_each_and_trim() {
    let cases = run(
        MANIFEST,
        TEMPLATE,
        r#"
describe 'demo' do
  it { is_expected.to compile }
  it { is_expected.to contain_file('/etc/demo.env').with_content(/^TTL=30d$/) }
  it { is_expected.to contain_file('/etc/demo.env').with_content(/^MAX=60$/) }
  it { is_expected.to contain_file('/etc/demo.env').with_content(/^ENV_A=1$\nENV_B=2$/) }
  it { is_expected.to contain_file('/etc/demo.env').with_content(/^BIG=yes$/) }
  it { is_expected.to contain_file('/etc/demo.env').without_content(/^\s+BIG/) }
  context 'ttl unset' do
    let(:params) { { 'ttl' => :undef } }
    it { is_expected.to contain_file('/etc/demo.env').without_content(/TTL=/) }
  end
end
"#,
    );
    assert_all_pass(&cases);
}

#[test]
fn not_to_contain_and_attribute_matchers() {
    let cases = run(
        MANIFEST,
        TEMPLATE,
        r#"
describe 'demo' do
  it { is_expected.not_to contain_exec('prune') }
  it { is_expected.not_to contain_file('/etc/gone') }
  context 'cleanup' do
    let(:params) { { 'cleanup' => true } }
    it { is_expected.to contain_exec('prune').with_onlyif(['/usr/bin/test -d /a', '/usr/bin/test -d /b']) }
    it { is_expected.to contain_exec('prune').with_onlyif('/usr/bin/test -d /a') }
    it { is_expected.to contain_file('/etc/gone').with_ensure('absent') }
    it { is_expected.to contain_file('/etc/gone').with(ensure: 'absent') }
    it { is_expected.not_to contain_file('/etc/demo.env').with_ensure('absent') }
  end
end
"#,
    );
    // `with_onlyif('/usr/bin/test -d /a')` against a 2-element array must NOT
    // match (rspec-puppet compares the whole value), so that example fails.
    let failing: Vec<_> = cases
        .iter()
        .filter(|(_, s, _)| *s != TestStatus::Passed)
        .collect();
    assert_eq!(failing.len(), 1, "{cases:#?}");
    assert!(failing[0].0.contains("with_onlyif") || format!("{failing:?}").contains("onlyif"));
}

#[test]
fn and_raise_error_and_relationship_matchers() {
    let cases = run(
        MANIFEST,
        TEMPLATE,
        r#"
describe 'demo' do
  it { is_expected.to contain_notify('after').that_requires('File[/etc/demo.env]') }
  it { is_expected.to compile.with_all_deps }
  context 'guard without cleanup' do
    let(:params) { { 'guard' => true } }
    it { is_expected.to compile.and_raise_error(/guard needs cleanup, got '30d'/) }
    it { is_expected.to compile.and_raise_error(/nonsense that does not match/) }
    it { is_expected.not_to compile }
  end
end
"#,
    );
    // Only the deliberately wrong regex may fail.
    let failing: Vec<_> = cases
        .iter()
        .filter(|(_, s, _)| *s != TestStatus::Passed)
        .collect();
    assert_eq!(failing.len(), 1, "{cases:#?}");
    assert!(
        failing[0]
            .2
            .clone()
            .unwrap_or_default()
            .contains("nonsense"),
        "{failing:#?}"
    );
}
