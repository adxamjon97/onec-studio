//! Port of tools/edt-xml/xml2edt.mjs + converters.mjs (driver). Converters are added one format at a time.
use crate::common::fs::{
    configurator_eol, list_files, read_file, rel_path, strip_bom, to_edt_text, write_file,
};
use crate::common::layout::{dump_rel, external_objects, external_rel, plan_from_xml, Plan};
use crate::common::warn::{warn, warn_file};
use anyhow::Result;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::Path;

#[derive(Default, Debug)]
pub struct Stats {
    pub written: usize,
    pub merged: usize,
    pub pending: BTreeMap<String, usize>,
    pub unknown: Vec<String>,
    pub failed: Vec<String>,
}

fn head_of(root: &Path, rel: &str) -> String {
    let mut buf = vec![0u8; 1024];
    let n = std::fs::File::open(rel_path(root, rel))
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

fn template_edt(root: &Path, rel: &str) -> Result<Vec<u8>> {
    let raw = read_file(root, rel)?;
    let t = String::from_utf8_lossy(strip_bom(&raw)).into_owned();
    if configurator_eol(&t.replace("\r\n", "\n")) != t {
        warn("loss", "template-line-ends", "EDT keeps every line end as CRLF: line ends inside texts come back by the Configurator rule");
    }
    Ok(crate::common::fs::crlf(&t).into_bytes())
}

fn convert(name: &str, root: &Path, rel: &str, _parts: &[String]) -> Option<Result<Vec<u8>>> {
    Some(match name {
        "object" => crate::to_edt::object::xml_to_mdo(root, rel, _parts),
        "schedule" => crate::to_edt::misc::schedule_to_edt(root, rel),
        "cmi" => crate::to_edt::misc::cmi_to_edt(root, rel),
        "rights" => crate::to_edt::misc::rights_to_edt(root, rel),
        "flowchart" => crate::to_edt::misc::flowchart_to_edt(root, rel),
        "template-htmldoc" => crate::to_edt::misc::htmldoc_to_edt(root, rel),
        "hpwa" => crate::to_edt::misc::hpwa_to_edt(root, rel),
        "cai" => return crate::to_edt::misc::cai_to_edt(root, rel),
        "parent-configurations" => return crate::to_edt::misc::distr_to_edt(root, rel),
        "text" => read_file(root, rel).map(|b| to_edt_text(&b)),
        "template-mxlx" => template_edt(root, rel),
        "template-dcs" => template_edt(root, rel).map(|b| {
            let t = String::from_utf8_lossy(&b).into_owned();
            if t.contains(":AnyIBRef<") {
                warn(
                    "loss",
                    "dcs-any-ib-ref",
                    "EDT keeps AnyIBRef as AnyRef: it comes back as AnyRef",
                );
            }
            t.replace(":AnyIBRef<", ":AnyRef<").into_bytes()
        }),
        _ => return None,
    })
}

pub fn xml2edt(dump: &Path, project: &Path, base_project: Option<&str>) -> Result<Stats> {
    let files = list_files(dump)?;
    let ext = external_objects(&files, &|r| head_of(dump, r));
    let tt_re = crate::re!(r"<TemplateType>([^<]+)</TemplateType>");
    let cache = std::cell::RefCell::new(HashMap::<String, Option<String>>::new());
    let read_tt = |rel: &str| -> Option<String> {
        let rel = if ext.is_empty() {
            rel.to_string()
        } else {
            dump_rel(rel)
        };
        cache
            .borrow_mut()
            .entry(rel.clone())
            .or_insert_with(|| {
                read_file(dump, &rel).ok().and_then(|b| {
                    tt_re
                        .captures(&String::from_utf8_lossy(&b))
                        .map(|c| c[1].to_string())
                })
            })
            .clone()
    };
    let plan: Vec<(String, Plan)> = files
        .iter()
        .map(|r| (r.clone(), plan_from_xml(&external_rel(r, &ext), &read_tt)))
        .collect();
    let mut merges: HashMap<String, Vec<String>> = HashMap::new();
    let mut st = Stats::default();
    for (rel, p) in &plan {
        if let Plan::Merge(o) = p {
            merges.entry(o.clone()).or_default().push(rel.clone());
            st.merged += 1;
        }
    }
    let src = project.join("src");
    // The files are converted on all cores and the results gathered in their order, as one pass would leave
    // them; two files with one target (never seen) keep the order of their writes on one thread.
    enum Done {
        Nothing,
        Unknown,
        Pending(String),
        Written(usize),
        Failed(String),
    }
    let mut targets = std::collections::HashSet::new();
    let unique = plan.iter().all(|(_, p)| match p {
        Plan::Text(t) | Plan::Binary(t) | Plan::Object(t) | Plan::Convert(t, _) => targets.insert(t.as_str()),
        _ => true,
    });
    let threads = if unique { crate::common::threads(16) } else { 1 };
    let progress = std::sync::Mutex::new(crate::common::progress::Progress::new("xml2edt", plan.len()));
    let next = std::sync::atomic::AtomicUsize::new(0);
    type Slot = std::sync::Mutex<Option<(Done, Vec<crate::common::warn::Warning>)>>;
    let results: Vec<Slot> = plan.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((rel, p)) = plan.get(i) else { break };
                if !matches!(p, Plan::Skip | Plan::Merge(_)) {
                    warn_file(rel);
                }
                let res: Result<Done> = (|| {
                    Ok(match p {
                        Plan::Skip | Plan::Merge(_) => Done::Nothing,
                        Plan::Unknown => {
                            warn("drop", "unknown-file", "no converter knows this file; not written");
                            Done::Unknown
                        }
                        Plan::Text(t) => {
                            write_file(&src, t, &to_edt_text(&read_file(dump, rel)?))?;
                            Done::Written(1)
                        }
                        Plan::Binary(t) => {
                            write_file(&src, t, &read_file(dump, rel)?)?;
                            Done::Written(1)
                        }
                        Plan::Object(t) | Plan::Convert(t, _) => {
                            let name = if let Plan::Convert(_, c) = p { *c } else { "object" };
                            let parts = merges.get(t).cloned().unwrap_or_default();
                            if name == "form" {
                                let (data, extra) = crate::to_edt::form::form_to_edt(dump, rel)?;
                                let dir = t.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
                                let mut n = 0;
                                for (path, bytes) in extra {
                                    write_file(&src, &format!("{dir}/{path}"), &bytes)?;
                                    n += 1;
                                }
                                write_file(&src, t, &data)?;
                                return Ok(Done::Written(n + 1));
                            }
                            match convert(name, dump, rel, &parts) {
                                Some(r) => {
                                    write_file(&src, t, &r?)?;
                                    Done::Written(1)
                                }
                                None => {
                                    warn("drop", "no-converter", &format!("{name} is not converted yet; not written"));
                                    Done::Pending(name.to_string())
                                }
                            }
                        }
                    })
                })();
                let done = res.unwrap_or_else(|e| Done::Failed(format!("{rel}: {e}")));
                *results[i].lock().unwrap() = Some((done, crate::common::warn::take()));
                progress.lock().unwrap().step(rel);
            });
        }
    });
    let mut ws = Vec::new();
    // warnings a run gives once (per mode, per value block): once here too, at the first file that gave it
    let mut once = std::collections::HashSet::new();
    for r in results {
        let (done, w) = r.into_inner().unwrap().expect("each file is processed");
        ws.extend(w.into_iter().filter(|w| match w.code.as_str() {
            // once per mode (the text adds the compatibility of the first form)
            "form-mode-not-learned" => once.insert((w.code.clone(), w.detail.split('/').next().unwrap_or("").to_string())),
            "mdo-ext-own-enum-value" => once.insert((w.code.clone(), w.detail.clone())),
            _ => true,
        }));
        match done {
            Done::Nothing => {}
            Done::Unknown => {}
            Done::Pending(c) => *st.pending.entry(c).or_default() += 1,
            Done::Written(n) => st.written += n,
            Done::Failed(e) => st.failed.push(e),
        }
    }
    st.unknown.extend(plan.iter().filter(|(_, p)| matches!(p, Plan::Unknown)).map(|(r, _)| r.clone()));
    crate::common::warn::extend(ws);
    progress.into_inner().unwrap().finish();
    let mut names: Vec<String> = ext.keys().cloned().collect();
    names.sort();
    for (path, data) in crate::to_edt::project::project_files(dump, &names, base_project)? {
        write_file(project, &path, &data)?;
        st.written += 1;
    }
    Ok(st)
}
