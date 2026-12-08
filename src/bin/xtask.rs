#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::undocumented_unsafe_blocks,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio, exit};

#[derive(Serialize)]
struct PlatformBin {
    dockex: String,
}

#[derive(Serialize, Deserialize)]
struct PackageRepository {
    #[serde(rename = "type")]
    repo_type: String,
    url: String,
}

#[derive(Serialize)]
struct PlatformPackageJson<'a> {
    name: String,
    version: &'a str,
    description: String,
    main: String,
    bin: PlatformBin,
    files: [&'a str; 1],
    os: [&'a str; 1],
    cpu: [&'a str; 1],
    repository: PackageRepository,
    license: &'a str,
}

#[derive(Serialize, Deserialize)]
struct PublishConfig {
    access: String,
}

#[derive(Serialize, Deserialize)]
struct RootPackageJson {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bin: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    files: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keywords: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    license: Option<String>,
    name: String,
    #[serde(
        rename = "optionalDependencies",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    optional_dependencies: BTreeMap<String, String>,
    #[serde(
        rename = "publishConfig",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    publish_config: Option<PublishConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repository: Option<PackageRepository>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scripts: Option<BTreeMap<String, String>>,
    version: String,
}

#[derive(Deserialize)]
struct PackageIdentity {
    name: String,
    version: String,
}

fn prepare_platform(
    platform: &str,
    arch: &str,
    version: &str,
    binary_path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let is_windows = platform == "win32";
    let binary_name = if is_windows { "dockex.exe" } else { "dockex" };
    let package_name = format!("@sinkaroid/dockex-{platform}-{arch}");
    let target_dir = Path::new("npm").join(format!("{platform}-{arch}"));
    let bin_dir = target_dir.join("bin");

    fs::create_dir_all(&bin_dir)?;
    let dest_bin = bin_dir.join(binary_name);
    fs::copy(binary_path, &dest_bin)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&dest_bin)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dest_bin, perms)?;
    }

    let pkg_json = PlatformPackageJson {
        name: package_name.clone(),
        version,
        description: format!("Native dockex binary for {platform}-{arch}"),
        main: format!("bin/{binary_name}"),
        bin: PlatformBin {
            dockex: format!("bin/{binary_name}"),
        },
        files: ["bin"],
        os: [platform],
        cpu: [arch],
        repository: PackageRepository {
            repo_type: "git".to_string(),
            url: "git+https://github.com/sinkaroid/dockex.git".to_string(),
        },
        license: "MIT",
    };

    fs::write(
        target_dir.join("package.json"),
        serde_json::to_string_pretty(&pkg_json)? + "\n",
    )?;

    fs::write(
        target_dir.join("README.md"),
        format!("# {package_name}\n\nPrebuilt binary of dockex for {platform}-{arch}.\n"),
    )?;

    println!("✅ Prepared platform package in {}", target_dir.display());
    Ok(())
}

fn build_optional_dependencies(version: &str) -> BTreeMap<String, String> {
    [
        "@sinkaroid/dockex-linux-x64",
        "@sinkaroid/dockex-linux-arm64",
        "@sinkaroid/dockex-darwin-x64",
        "@sinkaroid/dockex-darwin-arm64",
        "@sinkaroid/dockex-win32-x64",
    ]
    .into_iter()
    .map(|pkg| (pkg.to_string(), version.to_string()))
    .collect()
}

fn update_deps(version: &str) -> Result<(), Box<dyn std::error::Error>> {
    let pkg_path = Path::new("package.json");
    let content = fs::read_to_string(pkg_path)?;
    let mut pkg: RootPackageJson = serde_json::from_str(&content)?;

    pkg.version = version.to_string();
    pkg.optional_dependencies = build_optional_dependencies(version);

    fs::write(pkg_path, serde_json::to_string_pretty(&pkg)? + "\n")?;
    println!("✅ Updated package.json version to {version} with optionalDependencies.");
    Ok(())
}

fn publish(pkg_dir: &str, registry_url: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let target_path = Path::new(pkg_dir);
    let pkg_content = fs::read_to_string(target_path.join("package.json"))?;
    let pkg: PackageIdentity = serde_json::from_str(&pkg_content)?;

    let target_pkg = format!("{}@{}", pkg.name, pkg.version);
    let registry_label = registry_url.unwrap_or("npm");

    println!("Checking if {target_pkg} is already published on {registry_label}...");

    let npm_cmd_name = if cfg!(windows) { "npm.cmd" } else { "npm" };

    let mut check_cmd = Command::new(npm_cmd_name);
    check_cmd.args(["view", &target_pkg, "version", "--json"]);
    if let Some(reg) = registry_url {
        check_cmd.args(["--registry", reg]);
    }

    if let Ok(output) = check_cmd.output()
        && output.status.success()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.contains(&pkg.version) {
            println!("⏩ {target_pkg} is already published on {registry_label}. Skipping.");
            return Ok(());
        }
    }

    println!("🚀 Publishing {target_pkg} to {registry_label}...");
    let mut pub_cmd = Command::new(npm_cmd_name);
    pub_cmd.args(["publish", "--access", "public"]);
    if let Some(reg) = registry_url {
        pub_cmd.args(["--registry", reg]);
    }
    pub_cmd.current_dir(target_path);
    pub_cmd.stdin(Stdio::inherit());
    pub_cmd.stdout(Stdio::inherit());
    pub_cmd.stderr(Stdio::inherit());

    let status = pub_cmd.status()?;
    if !status.success() {
        eprintln!("❌ Failed to publish {target_pkg} to {registry_label}");
        exit(1);
    }

    println!("✅ Successfully published {target_pkg} to {registry_label}");
    Ok(())
}

fn main() {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let arg_refs: Vec<&str> = raw_args.iter().map(String::as_str).collect();

    let result = match arg_refs.as_slice() {
        ["prepare-platform", platform, arch, version, binary_path] => {
            prepare_platform(platform, arch, version, binary_path)
        }
        ["prepare-platform", ..] => {
            eprintln!(
                "Usage: cargo xtask prepare-platform <platform> <arch> <version> <binary_path>"
            );
            exit(1);
        }
        ["update-deps", version] => update_deps(version),
        ["update-deps", ..] => {
            eprintln!("Usage: cargo xtask update-deps <version>");
            exit(1);
        }
        ["publish", pkg_dir] => publish(pkg_dir, None),
        ["publish", pkg_dir, reg] => publish(pkg_dir, Some(reg)),
        ["publish", ..] => {
            eprintln!("Usage: cargo xtask publish <pkg_dir> [registry_url]");
            exit(1);
        }
        ["--help" | "-h" | "help", ..] => {
            println!("Cargo xtask - Automation tasks for dockex");
            println!("\nUsage:");
            println!("  cargo xtask prepare-platform <platform> <arch> <version> <binary_path>");
            println!("  cargo xtask update-deps <version>");
            println!("  cargo xtask publish <pkg_dir> [registry_url]");
            exit(0);
        }
        _ => {
            let command = arg_refs.first().copied().unwrap_or("");
            eprintln!("Unknown command: {command}");
            eprintln!("Available commands: prepare-platform, update-deps, publish");
            exit(1);
        }
    };

    if let Err(e) = result {
        eprintln!("❌ Error: {e}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_root_package_json_roundtrip_matches_repo_manifest() {
        let raw = include_str!("../../package.json");
        let parsed: RootPackageJson = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed.name, "@sinkaroid/dockex");
        assert!(parsed.optional_dependencies.contains_key("@sinkaroid/dockex-linux-x64"));

        let reserialized = serde_json::to_string_pretty(&parsed).unwrap();
        let reparsed: RootPackageJson = serde_json::from_str(&reserialized).unwrap();
        assert_eq!(reparsed.version, parsed.version);
        assert_eq!(reparsed.optional_dependencies, parsed.optional_dependencies);
    }
}
