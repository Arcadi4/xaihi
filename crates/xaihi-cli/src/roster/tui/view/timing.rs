use super::super::skills::Skill;
use super::{
    Ink::{self, *},
    plans::column,
    rgb,
};
use crate::roster::axis::FPS;
use unicode_width::UnicodeWidthStr;

pub(super) fn chart(skill: &Skill, width: usize) -> Vec<(Ink, String)> {
    let max = skill
        .branches
        .iter()
        .filter_map(|b| b.duration)
        .max()
        .unwrap_or(1);
    let mut lines = vec![
        (Accent, format!("{}    ·    {FPS} 帧 / 秒", skill.title)),
        (Muted, "同一比例   ▄ 可衔接   线尾为自然结束".into()),
    ];
    if skill.branches.is_empty() {
        lines.push((Muted, "暂无动作数据".into()));
    }
    for (i, b) in skill.branches.iter().enumerate() {
        let mut text = b.label.clone();
        if let Some(cost) = &b.cost {
            text.push_str(&format!("    {cost}"));
        }
        if let Some(cd) = b.cooldown.filter(|&v| v > 0.) {
            text.push_str(&format!("    基础冷却 {cd}s / {:.0}f", cd * f64::from(FPS)));
        }
        let follow = b
            .windows
            .iter()
            .map(|(a, b, n)| format!("{a}–{b}f 可接 {n}"))
            .collect::<Vec<_>>()
            .join("    ");
        if skill.basic && !follow.is_empty() {
            text.push_str(&" ".repeat(10usize.saturating_sub(text.width()).max(2)));
            text.push_str(&follow);
        }
        if i > 0 && (!skill.basic || (b.stage.is_none() && skill.branches[i - 1].stage.is_some())) {
            lines.push((Muted, " ".into()));
        }
        lines.push((Accent, text));
        if let Some(duration) = b.duration {
            let pos = |v: u32| {
                column(
                    f64::from(v),
                    f64::from(max),
                    width.saturating_sub(13).max(2),
                )
            };
            let mut track = vec!['─'; pos(duration) + 1];
            for &(a, b, _) in &b.windows {
                if a < duration {
                    track[pos(a)..=pos(b.min(duration))].fill('▄');
                }
            }
            lines.push((
                Lane(rgb(0, 124, 113)),
                format!("0f  {}  {duration}f", track.iter().collect::<String>()),
            ));
        } else {
            lines.push((Muted, "未记录自然时长".into()));
        }
        if !skill.basic && !follow.is_empty() {
            lines.push((Normal, follow));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::super::skills::Branch;
    use super::*;
    #[test]
    fn bars_share_one_scale_and_never_overrun_their_duration() {
        let skill = Skill {
            title: "测试".into(),
            basic: true,
            branches: [100, 200]
                .map(|d| Branch {
                    id: String::new(),
                    label: "A1".into(),
                    duration: Some(d),
                    windows: vec![(80, 130, "A2".into())],
                    stage: Some(1),
                    cooldown: None,
                    cost: None,
                })
                .into(),
        };
        let bars = chart(&skill, 54)
            .into_iter()
            .filter(|(_, s)| s.starts_with("0f"))
            .map(|(_, s)| s.matches(['─', '▄']).count())
            .collect::<Vec<_>>();
        assert_eq!(bars, [21, 41]);
    }
}
