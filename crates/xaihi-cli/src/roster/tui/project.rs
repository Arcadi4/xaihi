//! A report carries the actual imported document. Plans still need Endaxis
//! to resolve skills and validate the project before writing it.
use super::Item;
use crate::run;
use std::{
    env,
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

fn destination(input: &Path) -> Result<PathBuf, String> {
    let mut path = input.with_extension("endaxis.json");
    for n in 2.. {
        if !path.try_exists().map_err(|e| e.to_string())? {
            break;
        }
        path = input.with_extension(format!("{n}.endaxis.json"));
    }
    Ok(path)
}

pub(super) fn export(
    item: &Item,
    bundle: Option<&Path>,
    source: Option<&Path>,
) -> Result<String, String> {
    let input = Path::new(&item.location);
    let path = destination(input)?;
    let note = if let Some(r) = item.report.as_deref() {
        let text = r
            .axis
            .project
            .as_deref()
            .ok_or("旧报告未附项目，请用新版 run --report 重新生成")?;
        let doc: serde_json::Value = serde_json::from_str(text).map_err(|_| "项目 JSON 无效")?;
        if doc["kind"] != "EndaxisProject"
            || doc["schemaVersion"] != 4
            || doc["fps"] != 30
            || doc["createdWith"] != "xaihi"
            || doc["scenarios"].as_array().map(Vec::len) != Some(1)
            || doc["scenarios"][0]["battle"]["durationFrames"] != r.period * r.cycles
            || doc["scenarios"][0]["tracks"].as_array().map(Vec::len) != Some(4)
        {
            return Err("项目格式或时长与回放不符".into());
        }
        File::create_new(&path)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .map_err(|e| e.to_string())?;
        format!(
            "全 {} 轮{}",
            r.cycles,
            if r.ok { "" } else { " · 回放有异常" }
        )
    } else {
        if item.plan.is_none() {
            return Err("请先检查计划".into());
        }
        let source = run::backend(source)
            .ok_or("计划导出需 xaihi tui --source <Endaxis 目录> 或 XAIHI_ENDAXIS")?;
        let exe = env::current_exe().map_err(|e| e.to_string())?;
        let adapter = run::adapter(&exe).ok_or("缺少 tools/endaxis 适配器")?;
        let axis = input.extension().is_some_and(|ext| ext == "axis");
        let mut cmd = Command::new("bun");
        cmd.arg("--no-install");
        if axis {
            cmd.arg(adapter)
                .arg("--source")
                .arg(source)
                .arg("--cli")
                .arg(exe)
                .arg("--project")
                .arg(&path);
            if let Some(file) = bundle {
                cmd.arg("--bundle").arg(file);
            }
            cmd.arg("--").arg(input);
        } else {
            cmd.arg(adapter.with_file_name("export.mjs"))
                .arg("--source")
                .arg(source)
                .arg("--")
                .arg(input)
                .arg(&path);
        }
        let result = cmd.output().map_err(|e| format!("无法运行 Bun · {e}"))?;
        if !(result.status.success() || axis && result.status.code() == Some(2) && path.is_file()) {
            return Err(String::from_utf8_lossy(&result.stderr)
                .lines()
                .find(|s| !s.is_empty())
                .unwrap_or("项目转换失败")
                .into());
        }
        if !result.status.success() {
            "单轮 · 未通过验收"
        } else if !axis {
            "固定步骤 · 未模拟"
        } else {
            "单轮"
        }
        .to_owned()
    };
    Ok(format!("已导出 {note}  {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::tui::replay::Report;
    use serde_json::json;

    #[test]
    fn offline_export_preserves_text_and_never_replaces_a_project() {
        let root = env::temp_dir().join(format!(
            "xaihi-project-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let doc = json!({"kind":"EndaxisProject","schemaVersion":4,"createdWith":"xaihi","fps":30,
            "scenarios":[{"battle":{"durationFrames":600},"tracks":[{},{},{},{}]}]})
        .to_string();
        let r = json!({"schema":"xaihi.endaxis.loop.v1","backend":"endaxis","period":300,"cycles":2,"ok":true,"fps":30,
            "axis":{"observations":{"windows":[]},"endaxisProject":doc}});
        let mut item = Item {
            location: root.join("回放.json").display().to_string(),
            report: Report::read(&r.to_string()).map(Box::new),
            ..Default::default()
        };
        let existing = root.join("回放.endaxis.json");
        let second = root.join("回放.2.endaxis.json");
        std::fs::write(&existing, "keep").unwrap();
        export(&item, None, None).unwrap();
        assert_eq!(std::fs::read_to_string(&second).unwrap(), doc);
        assert_eq!(std::fs::read_to_string(&existing).unwrap(), "keep");
        item.report.as_mut().unwrap().cycles = 3;
        assert!(export(&item, None, None).is_err());
        item.report.as_mut().unwrap().axis.project = None;
        assert!(export(&item, None, None).is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        std::fs::remove_file(existing).unwrap();
        std::fs::remove_file(second).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
