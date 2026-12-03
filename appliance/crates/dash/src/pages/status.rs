//! Status: is the cache serving, how big is it, when was it last pushed to, what runs.

use cakeos_attic_ctl::protocol::UnitState;
use haiiro_gpui::{
    CodeBlock, HaiiroStyled, Ink, InkButton, ListRow, Progress, ProgressState, StatTile, Status,
    StatusBadge, button_row,
    gpui::{AnyElement, Context, div, prelude::*, px},
    heading, list, narration, seg,
};

use crate::app::Dash;
use crate::fmt;

/// A unit's state as a badge.
pub fn unit_badge(unit: &UnitState) -> StatusBadge {
    match (unit.active.as_str(), unit.sub.as_str()) {
        ("active", "running") => StatusBadge::new(Status::Ok, "running"),
        ("active", "exited") => StatusBadge::new(Status::Ok, "done"),
        ("active", sub) => StatusBadge::new(Status::Ok, sub.to_string()),
        ("activating" | "reloading" | "deactivating", sub) => {
            StatusBadge::new(Status::Busy, sub.to_string())
        }
        ("failed", _) => StatusBadge::new(Status::Bad, "failed"),
        _ => StatusBadge::new(Status::Off, "stopped"),
    }
}

/// What each unit is, for the person.
pub fn unit_words(unit: &str) -> (&'static str, &'static str) {
    match unit {
        "atticd.service" => ("atticd", "the cache"),
        "litestream.service" => ("litestream", "database backups"),
        "cakeos-attic-render.service" => ("render", "configs from settings"),
        "cakeos-attic-firewall.service" => ("firewall", "port for the proxy"),
        "nix-daemon.service" => ("nix-daemon", "updates"),
        _ => ("", ""),
    }
}

impl Dash {
    pub fn page_status(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = fmt::now();
        let Some(s) = &self.status.value else {
            return loading_or_error(
                self.status.loading,
                self.status.error.as_deref(),
                "Reading the status…",
            );
        };
        let cache = s.cache.clone().unwrap_or_default();
        let (stored, stored_unit) = fmt::bytes_parts(cache.stored_bytes);
        let (up, up_unit) = fmt::duration_parts(s.uptime_secs);
        let last_push = cache
            .last_push
            .as_deref()
            .map(|t| fmt::ago_rfc3339(t, now))
            .unwrap_or_else(|| "never".into());
        let atticd_up = s
            .units
            .iter()
            .any(|u| u.unit == "atticd.service" && u.active == "active");

        let tiles = div()
            .flex()
            .flex_row()
            .gap(px(16.))
            .px(px(8.))
            .child(
                StatTile::new("in the bucket", stored)
                    .unit(stored_unit)
                    .note(format!("{} to clients", fmt::bytes(cache.nar_bytes)))
                    .off(s.cache.is_none())
                    .flex_1(),
            )
            .child(
                StatTile::new("paths", cache.objects.to_string())
                    .note(format!("last push {last_push}"))
                    .off(s.cache.is_none())
                    .flex_1(),
            )
            .child(
                StatTile::new("uptime", up)
                    .unit(up_unit)
                    .note(if s.reboot_needed {
                        "a reboot is waiting".to_string()
                    } else {
                        format!(
                            "on {}",
                            fmt::system_version(s.current_system.as_deref().unwrap_or(""))
                        )
                    })
                    .flex_1(),
            );

        let services = list().children(s.units.iter().map(|u| {
            let (name, what) = unit_words(&u.unit);
            let name = if name.is_empty() {
                u.unit.trim_end_matches(".service").to_string()
            } else {
                name.to_string()
            };
            let since = u
                .since
                .as_deref()
                .filter(|_| u.active == "active")
                .map(|t| {
                    format!(
                        "{what} · up {}",
                        fmt::ago_rfc3339(t, now).trim_end_matches(" ago")
                    )
                })
                .unwrap_or_else(|| what.to_string());
            ListRow::new(SharedId::from(u.unit.clone()), name)
                .meta(since)
                .tab_stop(false)
                .child(unit_badge(u))
        }));

        let disks = div().flex().flex_col().gap(px(10.)).px(px(8.)).children(
            // ctl reports each file system once, named by the first path on it it looked at
            // (the state directory, then /nix/store); on the appliance that is one disk.
            s.disks.iter().map(|d| {
                let used = d.total_bytes.saturating_sub(d.free_bytes);
                let fraction = if d.total_bytes == 0 {
                    0.
                } else {
                    used as f32 / d.total_bytes as f32
                };
                let state = if fraction > 0.9 {
                    ProgressState::Failed
                } else {
                    ProgressState::Running
                };
                Progress::new(
                    if s.disks.len() == 1 {
                        "disk".to_string()
                    } else {
                        format!("disk {}", d.path)
                    },
                    fraction,
                )
                .count(format!(
                    "{} of {} used",
                    fmt::bytes(used),
                    fmt::bytes(d.total_bytes)
                ))
                .state(state)
            }),
        );

        let key = CodeBlock::new()
            .line([
                seg("substituters = ", Ink::Muted),
                seg(s.substituter.clone(), Ink::Foam),
            ])
            .line([
                seg("trusted-public-keys = ", Ink::Muted),
                seg(
                    s.public_key
                        .clone()
                        .unwrap_or_else(|| "(not made yet)".into()),
                    Ink::Iris,
                ),
            ]);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(div().flex().px(px(8.)).pb(px(12.)).child(if !s.configured {
                StatusBadge::new(Status::Warn, "settings incomplete")
            } else if atticd_up {
                StatusBadge::new(Status::Ok, format!("serving {}", s.cache_name))
            } else {
                StatusBadge::new(Status::Bad, "the cache is down")
            }))
            .child(tiles)
            .child(heading("services"))
            .child(services)
            .when(s.units.is_empty(), |page| {
                page.child(narration("No service could be read."))
            })
            .child(heading("this machine"))
            .child(disks)
            .when(s.disks.is_empty(), |page| {
                page.child(narration("The disk could not be read."))
            })
            .child(heading("for nix.conf"))
            .child(div().px(px(8.)).child(key))
            .when(!s.problems.is_empty(), |page| {
                page.child(heading("could not read")).children(
                    s.problems
                        .iter()
                        .map(|p| narration(p.clone()).ink(Ink::Love)),
                )
            })
            .child(div().flex_1())
            .child(
                button_row().child(
                    InkButton::new(
                        "st-refresh",
                        if self.status.loading {
                            "reading…"
                        } else {
                            "refresh"
                        },
                    )
                    .flat()
                    .disabled(self.status.loading)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_status(cx))),
                ),
            )
            .into_any_element()
    }
}

type SharedId = haiiro_gpui::gpui::SharedString;

/// The body of a page that has nothing to show yet.
pub fn loading_or_error(loading: bool, error: Option<&str>, words: &str) -> AnyElement {
    match error {
        Some(e) if !loading => narration(e.to_string()).ink(Ink::Love).into_any_element(),
        _ => narration(words.to_string()).into_any_element(),
    }
}
