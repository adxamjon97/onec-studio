//! Event handlers of a form and its items: `{n, (event, "handler")×n, 1, 0, (event, 0, 1)×n}`.
use super::cells::{attr, fs};
use super::ctx::Ctx;
use super::data::{names, t, SK};
use crate::to_bin::brace::B;
use crate::tree::parse::Element;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Event ids by kind where one name has several ids.
pub fn kind_event_ids(tag: &str) -> Vec<(String, String)> {
    let fixed: &[(&str, &str)] = match tag {
        "UsualGroup" => &[("Click", "a3da1388-983a-4d28-87f2-5096d7e3a4ef")],
        "HTMLDocumentField" => &[
            ("BeforePrint", "7de586c4-b5b7-40f7-917f-8049b127e015"),
            ("OnChange", "fe115cc8-9e33-4684-a166-bd5136fe7a9f"),
        ],
        "CalendarField" => &[
            ("Selection", "2feb1ee9-b750-4352-bb4c-67ba1c608dc6"),
            ("OnPeriodOutput", "1490ede6-6f33-4c6d-b971-53b2541331ea"),
            ("OnActivateDate", "3793cac5-9f9a-4b7c-adda-386e5cccf794"),
            ("DragCheck", "0d644ff6-443b-4390-86fa-7f9105e42711"),
            ("Drag", "8ad48496-8d0b-4f6c-ae48-99d95227884b"),
        ],
        "ChartField" => &[
            ("Selection", "515cd17b-dd4c-4181-bbbf-8676467acf49"),
            ("DetailProcessing", "650da4af-3233-4ce0-a1ae-23f87a226eee"),
            ("OnActivate", "97b47b15-7987-4fb4-915f-3ed53d69adfa"),
        ],
        "SpreadSheetDocumentField" => &[("URLProcessing", "06d41ccc-4e8a-46f8-aeff-b3303cf753d2")],
        "GraphicalSchemaField" => &[
            ("Selection", "3c3da18f-fc18-4f77-8c2d-96c25bec40a5"),
            ("OnActivate", "83c14f85-ab1f-4c77-bd3b-81970b72543b"),
        ],
        "GanttChartField" => &[
            ("OnChange", "fe115cc8-9e33-4684-a166-bd5136fe7a9f"),
            ("Selection", "3aab5acd-9e00-4d33-8242-3cdb677bb0f3"),
            ("OnIntervalEditEnd", "fe4544e7-5b1a-441c-8ab9-198137e6d3c7"),
            ("OnActivateValue", "cb9edbbe-3f19-4173-b664-e2cfe2c4b7e7"),
            ("BeforeExpand", "ebd6ed3f-b3f2-4918-aad3-56bddfc7aa40"),
        ],
        "Form" => &[
            ("ValueChoice", "0bf5cb1e-85d7-4344-8e8e-e8e131006339"),
            (
                "BeforeLoadUserSettingsAtServer",
                "40925042-2517-455b-a600-d68282829334",
            ),
            (
                "OnUpdateUserSettingSetAtServer",
                "d817bccf-504e-4133-a79a-dd16e3a4df73",
            ),
            (
                "OnLoadUserSettingsAtServer",
                "7b15b3db-1cd0-4e1d-a74b-2c972c9e2226",
            ),
            (
                "OnSaveUserSettingsAtServer",
                "961ee7c6-0327-422b-adcb-97a90c46753d",
            ),
        ],
        "Table" => &[
            (
                "BeforeLoadUserSettingsAtServer",
                "c41e7b98-098c-433e-8ac3-56ec2a2c49e2",
            ),
            (
                "OnUpdateUserSettingSetAtServer",
                "e91128e6-621d-4dc8-b12e-bd65aeb37e2d",
            ),
            (
                "OnLoadUserSettingsAtServer",
                "336b3ee5-d67f-4651-b098-e2c53f8317e2",
            ),
            (
                "OnSaveUserSettingsAtServer",
                "a73dae96-734d-42e4-8ae7-b70249ecd233",
            ),
        ],
        _ => &[],
    };
    let mut out: Vec<(String, String)> = fixed
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    if tag == "PlannerField" {
        if let Some(m) = t("PLANNER_EVENTS").as_object() {
            for (id, n) in m {
                if let Some(n) = n.as_str() {
                    out.push((n.into(), id.clone()));
                }
            }
        }
    }
    out
}

/// The ids the records of a kind were seen with.
static EVENT_IDS_OF: LazyLock<HashMap<String, Vec<String>>> = LazyLock::new(|| {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (k, v) in SK.iter() {
        let tag = k.split(' ').nth(1).unwrap_or("").to_string();
        if let Some(ids) = v.get("eventIds").and_then(|x| x.as_array()) {
            let e = out.entry(tag).or_default();
            for u in ids.iter().filter_map(|x| x.as_str()) {
                if !e.iter().any(|x| x == u) {
                    e.push(u.into());
                }
            }
        }
    }
    out
});

/// Where a kind keeps an event (by id): a path in the record.
pub static EVENT_AT_OF: LazyLock<HashMap<String, HashMap<String, Vec<usize>>>> =
    LazyLock::new(|| {
        let mut out: HashMap<String, HashMap<String, Vec<usize>>> = HashMap::new();
        let path = |v: &serde_json::Value| super::cells::path_of(v);
        for (k, v) in SK.iter() {
            let tag = k.split(' ').nth(1).unwrap_or("").to_string();
            if let Some(m) = v.get("eventAt").and_then(|x| x.as_object()) {
                let o = out.entry(tag).or_default();
                for (u, p) in m {
                    o.entry(u.clone()).or_insert_with(|| path(p));
                }
            }
        }
        for (k, v) in SK.iter() {
            let tag = k.split(' ').nth(1).unwrap_or("").to_string();
            let (Some(ev), Some(ids)) = (
                v.get("events").filter(|e| e.is_array()),
                v.get("eventIds").and_then(|x| x.as_array()),
            ) else {
                continue;
            };
            let o = out.entry(tag).or_default();
            for u in ids.iter().filter_map(|x| x.as_str()) {
                o.entry(u.into()).or_insert_with(|| path(ev));
            }
        }
        let mut set = |tag: &str, ids: &[&str], p: &[usize]| {
            let o = out.entry(tag.into()).or_default();
            for id in ids {
                o.insert(id.to_string(), p.to_vec());
            }
        };
        set(
            "InputField",
            &[
                "aeba313d-c467-44b3-b4a2-956340932c8f",
                "49ede602-af78-4a50-b821-ec81f6778f2d",
                "9d59f117-9183-4044-be98-829c9cd48754",
                "e6e68c5f-dc83-43c1-b6ca-438be00b77c1",
                "f75a0501-1b1e-4107-b3c8-d42cf3c76f78",
                "26b8cded-3de1-4118-90ea-08e3cde193ec",
            ],
            &[39, 36],
        );
        let cal: Vec<String> = kind_event_ids("CalendarField")
            .into_iter()
            .map(|x| x.1)
            .collect();
        set(
            "CalendarField",
            &cal.iter().map(String::as_str).collect::<Vec<_>>(),
            &[39, 14],
        );
        set(
            "PictureField",
            &[
                "0d644ff6-443b-4390-86fa-7f9105e42711",
                "8ad48496-8d0b-4f6c-ae48-99d95227884b",
            ],
            &[39, 16],
        );
        set(
            "GraphicalSchemaField",
            &[
                "3c3da18f-fc18-4f77-8c2d-96c25bec40a5",
                "83c14f85-ab1f-4c77-bd3b-81970b72543b",
            ],
            &[39, 6],
        );
        set(
            "GanttChartField",
            &["fe115cc8-9e33-4684-a166-bd5136fe7a9f"],
            &[40],
        );
        set(
            "GanttChartField",
            &[
                "3aab5acd-9e00-4d33-8242-3cdb677bb0f3",
                "fe4544e7-5b1a-441c-8ab9-198137e6d3c7",
                "cb9edbbe-3f19-4173-b664-e2cfe2c4b7e7",
                "ebd6ed3f-b3f2-4918-aad3-56bddfc7aa40",
            ],
            &[39, 5],
        );
        set(
            "SpreadSheetDocumentField",
            &[
                "61455593-0982-4415-bc2e-2e8722a7abd0",
                "06d41ccc-4e8a-46f8-aeff-b3303cf753d2",
            ],
            &[39, 18],
        );
        set(
            "SpreadSheetDocumentField",
            &["fe115cc8-9e33-4684-a166-bd5136fe7a9f"],
            &[40],
        );
        set(
            "ChartField",
            &[
                "515cd17b-dd4c-4181-bbbf-8676467acf49",
                "650da4af-3233-4ce0-a1ae-23f87a226eee",
                "97b47b15-7987-4fb4-915f-3ed53d69adfa",
                "b62a217b-7727-40c9-9651-3773fdcd8360",
            ],
            &[39, 5],
        );
        set(
            "HTMLDocumentField",
            &["7de586c4-b5b7-40f7-917f-8049b127e015"],
            &[39, 5],
        );
        set(
            "HTMLDocumentField",
            &["fe115cc8-9e33-4684-a166-bd5136fe7a9f"],
            &[40],
        );
        out
    });

static EVENT_ID: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut out = HashMap::new();
    if let Some(extra) = t("EXTRA_EVENTS").as_object() {
        for (u, n) in extra {
            if let Some(n) = n.as_str() {
                out.entry(n.to_string()).or_insert_with(|| u.clone());
            }
        }
    }
    if let Some(ev) = names("events").as_object() {
        for (u, n) in ev {
            if let Some(n) = n.as_str() {
                out.insert(n.to_string(), u.clone());
            }
        }
    }
    out
});

/// An event's id by its name, for a kind.
pub fn event_id(name: &str, tag: &str, ctx: &Ctx) -> Option<String> {
    if let Some((_, id)) = kind_event_ids(tag).into_iter().find(|(n, _)| n == name) {
        return Some(id);
    }
    let main = ctx.main_type.as_deref().unwrap_or("");
    if tag == "Form" && main.starts_with("cfg:DocumentObject.") {
        match name {
            "BeforeWrite" => return Some("8a5894c9-d2ff-4c1d-b433-89cc352bbfbc".into()),
            "BeforeWriteAtServer" => return Some("8f42e083-be92-4102-b1f0-fa58452c1a63".into()),
            "NewWriteProcessing" => return Some("3b644f4f-055f-4808-bdc6-a50ce895e4d9".into()),
            _ => {}
        }
    }
    let fixed = match (tag, name) {
        ("SpreadSheetDocumentField", "Selection") => Some("22287505-97d8-4258-a318-209e2493f7eb"),
        ("SpreadSheetDocumentField", "DetailProcessing") => {
            Some("2988b2a5-c887-4928-94ae-5d0c9c31e999")
        }
        ("SpreadSheetDocumentField", "BeforeWrite") => Some("b7646583-04d3-4905-8f04-8985914bd1b7"),
        ("ExtendedTooltip", "URLProcessing") => Some("d710ea07-5c96-4c43-ab6e-e138d3653780"),
        ("ExtendedTooltip", "Click") => Some("11707a99-4eb9-4373-bc8c-84891483a034"),
        _ => None,
    };
    if let Some(f) = fixed {
        return Some(f.into());
    }
    let events = names("events");
    let extra = t("EXTRA_EVENTS");
    if let Some(seen) = EVENT_IDS_OF.get(tag) {
        for u in seen {
            if events.get(u).and_then(|x| x.as_str()) == Some(name)
                || extra.get(u).and_then(|x| x.as_str()) == Some(name)
            {
                return Some(u.clone());
            }
        }
    }
    EVENT_ID.get(name).cloned()
}

fn is_uuid36(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// `{n, (event, "handler")×n, 1, 0, (event, 0, 1)×n}` of `<Event>` elements.
pub fn events_block(list: &[&Element], ctx: &mut Ctx, owner: &str, tag: Option<&str>) -> B {
    if list.iter().any(|e| attr(e, "callType").is_some()) {
        return borrowed_events(list, ctx, owner, tag);
    }
    let mut out = vec![B::from("0")];
    let mut tail = Vec::new();
    let mut rows: Vec<(String, B)> = Vec::new();
    for e in list {
        let name = attr(e, "name").unwrap_or("");
        let u = if is_uuid36(name) {
            Some(name.to_string())
        } else {
            event_id(name, tag.unwrap_or(owner), ctx)
        };
        let Some(u) = u else {
            ctx.note(format!("{owner}: событие {name}"));
            continue;
        };
        rows.push((u, fs(&e.text)));
    }
    // ibcmd 8.3.25 keeps the events by their ids; EDT exports them so (ST-33: a form built by ibcmd 8.3.27
    // from EDT's export of the project)
    if ctx.opts.format == "83" && ctx.opts.release <= 25 || ctx.opts.events_by_id {
        rows.sort_by(|a, b| a.0.cmp(&b.0));
    }
    for (u, handler) in rows {
        out.push(B::from(u.clone()));
        out.push(handler);
        tail.extend([B::from(u), B::from("0"), B::from("1")]);
    }
    out[0] = B::from((out.len() - 1) / 2);
    out.extend([B::from("1"), B::from("0")]);
    out.extend(tail);
    B::L(out)
}

/// An adopted form's events: before or instead, and after.
fn borrowed_events(list: &[&Element], ctx: &mut Ctx, owner: &str, tag: Option<&str>) -> B {
    struct By {
        before: String,
        mode: &'static str,
        after: Option<String>,
    }
    let mut order: Vec<(String, By)> = Vec::new();
    for e in list {
        let name = attr(e, "name").unwrap_or("");
        let u = if is_uuid36(name) {
            Some(name.to_string())
        } else {
            event_id(name, tag.unwrap_or(owner), ctx)
        };
        let Some(u) = u else {
            ctx.note(format!("{owner}: событие {name}"));
            continue;
        };
        if !order.iter().any(|(k, _)| *k == u) {
            order.push((
                u.clone(),
                By {
                    before: String::new(),
                    mode: "0",
                    after: None,
                },
            ));
        }
        let by = &mut order.iter_mut().find(|(k, _)| *k == u).unwrap().1;
        let ct = attr(e, "callType").unwrap_or("Before");
        if ct == "After" {
            by.after = Some(e.text.clone());
        } else {
            by.before = e.text.clone();
            if ct == "Override" {
                by.mode = "2";
            }
        }
    }
    let mut out = vec![B::from(order.len())];
    let mut tail = Vec::new();
    for (u, by) in &order {
        out.push(B::from(u));
        out.push(fs(&by.before));
        tail.push(B::from(u));
        tail.push(B::from(by.mode));
        match &by.after {
            Some(a) => tail.extend([B::from("2"), fs(a), B::from("1")]),
            None => tail.push(B::from("1")),
        }
    }
    out.extend([B::from("1"), B::from("0")]);
    out.extend(tail);
    B::L(out)
}
