use crate::mojang::{OsRule, Rule};

pub(crate) fn current_os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub(crate) fn default_java_bin() -> String {
    if cfg!(target_os = "windows") {
        "java.exe".to_string()
    } else {
        "java".to_string()
    }
}

pub(crate) fn classpath_separator() -> &'static str {
    if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    }
}

pub(crate) fn library_allowed_on_current_os(rules: &Option<Vec<Rule>>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    let target_os = current_os_name();
    let target_arch = std::env::consts::ARCH;

    let mut allowed = false;
    for rule in rules {
        let matches_os = match &rule.os {
            None => true,
            Some(os) => {
                let os_ok = os.name.as_deref().map(|n| n == target_os).unwrap_or(true);
                let arch_ok = os
                    .arch
                    .as_deref()
                    .map(|a| match a {
                        "x86" => target_arch == "x86",
                        "x86_64" => target_arch == "x86_64",
                        "aarch64" => target_arch == "aarch64",
                        other => target_arch == other,
                    })
                    .unwrap_or(true);
                os_ok && arch_ok
            }
        };
        if matches_os {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

pub(crate) fn classifier_matches_current_os(key: &str) -> bool {
    let arch = std::env::consts::ARCH;
    if cfg!(target_os = "windows") {
        key.starts_with("natives-windows")
            && (arch != "x86_64" || !key.contains("32"))
            && !key.contains("arm")
    } else {
        key.starts_with("natives-linux") && !key.contains("arm")
    }
}

// Keep the unused import explicit for clarity when editing.
#[allow(dead_code)]
fn _keep_os_rule_type(_: &OsRule) {}
