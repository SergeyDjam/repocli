//! Synthesis writer, matching `URPM.xs::Pkg_build_info()` from URPM 4.62.
//!
//! Field order is significant: dependencies first, then summary/filesize,
//! with the `@info@` line last. Dependency entries are joined with '@' and
//! already carry their `[op evr]` suffix (see `URPM::print_list_entry`).

use anyhow::Result;
use std::collections::HashSet;
use std::io::Write;

use crate::rpm::RpmInfo;

fn write_list<W: Write>(writer: &mut W, name: &str, values: &[String]) -> std::io::Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    writeln!(writer, "@{}@{}", name, values.join("@"))
}

pub fn write_synthesis<W: Write>(
    writer: &mut W,
    packages: &[RpmInfo],
    _file_deps: Option<&HashSet<String>>,
) -> Result<()> {
    for pkg in packages {
        write_list(writer, "provides", &pkg.provides)?;
        write_list(writer, "conflicts", &pkg.conflicts)?;
        write_list(writer, "obsoletes", &pkg.obsoletes)?;
        write_list(writer, "requires", &pkg.requires)?;
        write_list(writer, "suggests", &pkg.suggests)?;

        if !pkg.summary.is_empty() {
            writeln!(writer, "@summary@{}", pkg.summary)?;
        }
        if pkg.size != 0 {
            writeln!(writer, "@filesize@{}", pkg.size)?;
        }

        let epoch = pkg.epoch.unwrap_or(0);
        // URPM::pack_header(): append "@<disttag>@<distepoch>" when either is present.
        let dist = if pkg.disttag.is_some() || pkg.distepoch.is_some() {
            format!(
                "@{}@{}",
                pkg.disttag.as_deref().unwrap_or(""),
                pkg.distepoch.as_deref().unwrap_or("")
            )
        } else {
            String::new()
        };
        writeln!(
            writer,
            "@info@{}@{}@{}@{}{}",
            pkg.fullname(),
            epoch,
            pkg.size,
            pkg.group,
            dist
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpm::RpmReaderRegistry;

    #[test]
    fn matches_urpm_field_order() {
        let pkg = RpmInfo {
            name: "zstd".to_string(),
            version: "1.5.6".to_string(),
            release: "1".to_string(),
            arch: "x86_64".to_string(),
            size: 12345,
            group: "Development/Tools".to_string(),
            summary: "Fast compression".to_string(),
            provides: vec!["zstd[== 1.5.6-1]".to_string()],
            requires: vec!["libc[>= 2.0]".to_string(), "libz[>= 1.0]".to_string()],
            ..Default::default()
        };

        let mut out = Vec::new();
        write_synthesis(&mut out, &[pkg], None).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(
            text,
            concat!(
                "@provides@zstd[== 1.5.6-1]\n",
                "@requires@libc[>= 2.0]@libz[>= 1.0]\n",
                "@summary@Fast compression\n",
                "@filesize@12345\n",
                "@info@zstd-1.5.6-1.x86_64@0@12345@Development/Tools\n"
            )
        );
    }

    #[test]
    fn writes_suggests_and_dist_fields() {
        let pkg = RpmInfo {
            name: "zstd".to_string(),
            version: "1.5.6".to_string(),
            release: "1".to_string(),
            arch: "x86_64".to_string(),
            size: 12345,
            group: "Archiving/Compression".to_string(),
            disttag: Some("R".to_string()),
            distepoch: Some("11".to_string()),
            suggests: vec!["zstd-doc[>= 1.0]".to_string()],
            ..Default::default()
        };

        let mut out = Vec::new();
        write_synthesis(&mut out, &[pkg], None).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(
            text,
            concat!(
                "@suggests@zstd-doc[>= 1.0]\n",
                "@filesize@12345\n",
                "@info@zstd-1.5.6-1.x86_64@0@12345@Archiving/Compression@R@11\n"
            )
        );
    }

    #[test]
    fn info_line_uses_dist_fields_from_real_package() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/apk-tools-2.14.11-1-R110.x86_64.rpm");
        let info = RpmReaderRegistry::default().read(&path).unwrap();

        let mut out = Vec::new();
        write_synthesis(&mut out, &[info], None).unwrap();
        let text = String::from_utf8(out).unwrap();
        let info_line = text.lines().find(|l| l.starts_with("@info@")).unwrap();
        assert!(
            info_line.ends_with("@R11@0"),
            "unexpected @info@ line: {}",
            info_line
        );
    }
}
