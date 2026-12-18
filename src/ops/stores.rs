use super::*;

const WEBSITES: &str = "V1/store/websites";
const GROUPS: &str = "V1/store/storeGroups";
const VIEWS: &str = "V1/store/storeViews";
const CONFIGS: &str = "V1/store/storeConfigs";

fn active(view: &Value) -> bool {
    !matches!(&view["is_active"], Value::Bool(false)) && !id_matches(&view["is_active"], "0")
}

fn key(row: &Value, field: &str) -> Result<String> {
    match &row[field] {
        Value::Number(n) => Ok(n.to_string()),
        Value::String(s) if !s.is_empty() => Ok(s.clone()),
        _ => Err(Error::Execution(format!("Missing store field: {field}"))),
    }
}

fn unique<'a>(rows: &'a [Value], field: &str, value: &str) -> Result<&'a Value> {
    let mut matched = rows.iter().filter(|row| id_matches(&row[field], value));
    match (matched.next(), matched.next()) {
        (Some(row), None) => Ok(row),
        _ => Err(Error::Execution(format!(
            "Expected one store record with {field} '{value}'"
        ))),
    }
}

fn context(site: &Value, group: &Value, view: &Value) -> Value {
    let mut row = json!({
        "website_id":site["id"],"website_code":site["code"],"website_name":site["name"],
        "store_group_id":group["id"],"store_group_name":group["name"],"store_group_code":group["code"],
        "root_category_id":group["root_category_id"],"store_id":view["id"],"store_name":view["name"],
        "store_code":view["code"],"is_active":view["is_active"]
    });
    if let Some(config) = view.get("config") {
        for field in [
            "locale",
            "timezone",
            "base_url",
            "secure_base_url",
            "base_currency_code",
            "default_display_currency_code",
        ] {
            row[field] = config[field].clone();
        }
        row["currency"] = config["default_display_currency_code"].clone();
        row["config"] = config.clone();
    }
    row
}

impl<T: Transport> Runner<'_, '_, T> {
    fn store_rows(&mut self, path: &str) -> Result<Vec<Value>> {
        match self.client.get(path, &[])? {
            Value::Array(rows) if rows.iter().all(Value::is_object) => Ok(rows),
            _ => Err(Error::Execution(format!(
                "Expected a store list from {path}"
            ))),
        }
    }

    pub(super) fn stores(&mut self, p: &Params) -> Result<Vec<Value>> {
        let op = p.operation.value;
        match op {
            "locale.list" | "timezone.list" => {
                let field = if op == "locale.list" {
                    "locale"
                } else {
                    "timezone"
                };
                let rows = self.store_rows(CONFIGS)?;
                let distinct = rows
                    .iter()
                    .filter_map(|row| row[field].as_str())
                    .collect::<std::collections::BTreeSet<_>>();
                Ok(emit(json!(distinct), p.output_mode()?, field))
            }
            "website.defaultStoreGroup" => {
                let id = p.required("id", "Website ID")?;
                let sites = self.store_rows(WEBSITES)?;
                let group = key(unique(&sites, "id", &id)?, "default_group_id")?;
                Ok(vec![
                    unique(&self.store_rows(GROUPS)?, "id", &group)?.clone(),
                ])
            }
            "store.resolve" | "store.hierarchy" => self.hierarchy(p),
            "website.getByCode" | "storeGroup.getByCode" | "storeView.getByCode" => {
                let path = match op {
                    "website.getByCode" => WEBSITES,
                    "storeGroup.getByCode" => GROUPS,
                    _ => VIEWS,
                };
                let code = p.required("code", "Code")?;
                Ok(vec![
                    unique(&self.store_rows(path)?, "code", &code)?.clone(),
                ])
            }
            "storeView.config" => {
                let id = p.required("id", "Store view ID")?;
                Ok(vec![unique(&self.store_rows(CONFIGS)?, "id", &id)?.clone()])
            }
            "storeGroup.rootCategory" | "storeGroup.defaultStoreView" => {
                let id = p.required("id", "Group ID")?;
                let groups = self.store_rows(GROUPS)?;
                let group = unique(&groups, "id", &id)?;
                if op == "storeGroup.rootCategory" {
                    let root = key(group, "root_category_id")?;
                    Ok(vec![self.client.get(
                        &format!("V1/categories/{}", encode_component(&root)),
                        &[],
                    )?])
                } else {
                    let view = key(group, "default_store_id")?;
                    Ok(vec![unique(&self.store_rows(VIEWS)?, "id", &view)?.clone()])
                }
            }
            "website.storeGroups"
            | "website.storeViews"
            | "storeGroup.storeViews"
            | "storeView.active" => {
                let path = if op == "website.storeGroups" {
                    GROUPS
                } else {
                    VIEWS
                };
                let field = if op == "storeGroup.storeViews" {
                    "store_group_id"
                } else {
                    "website_id"
                };
                let id = if op == "storeView.active" {
                    None
                } else {
                    Some(p.required("id", "ID")?)
                };
                let rows = self
                    .store_rows(path)?
                    .into_iter()
                    .filter(|r| match &id {
                        Some(id) => id_matches(&r[field], id),
                        None => active(r) && !id_matches(&r["id"], "0"),
                    })
                    .collect();
                Ok(emit(Value::Array(rows), p.output_mode()?, "value"))
            }
            _ => Err(Error::Config(format!("Unsupported operation {op}"))),
        }
    }

    fn hierarchy(&mut self, p: &Params) -> Result<Vec<Value>> {
        let resolve = p.operation.value == "store.resolve";
        let code = if resolve {
            Some(p.required("code", "Store view code")?)
        } else {
            None
        };
        let layout = p.select("layout", &["nested", "website", "group", "view"], "nested")?;
        let admin = p.flag("includeAdmin")?;
        let inactive = p.flag("includeInactive")?;
        let mut sites = self.store_rows(WEBSITES)?;
        let groups = self.store_rows(GROUPS)?;
        let mut views = self.store_rows(VIEWS)?;
        if resolve || p.flag("includeConfig")? {
            let configs = self.store_rows(CONFIGS)?;
            for view in &mut views {
                let id = key(view, "id")?;
                if let Some(config) = configs.iter().find(|c| id_matches(&c["id"], &id)) {
                    view["config"] = config.clone();
                }
            }
        }
        if let Some(code) = code {
            let view = unique(&views, "code", &code)?;
            let group = unique(&groups, "id", &key(view, "store_group_id")?)?;
            let site = unique(&sites, "id", &key(group, "website_id")?)?;
            return Ok(vec![context(site, group, view)]);
        }
        sites.retain(|s| admin || !id_matches(&s["id"], "0"));
        let mut flat = vec![];
        for site in &mut sites {
            let id = key(site, "id")?;
            let mut children = vec![];
            for group in groups.iter().filter(|g| id_matches(&g["website_id"], &id)) {
                let gid = key(group, "id")?;
                let mut group = group.clone();
                let mut assigned = vec![];
                for view in views
                    .iter()
                    .filter(|v| id_matches(&v["store_group_id"], &gid) && (inactive || active(v)))
                {
                    if layout == "view" {
                        flat.push(context(site, &group, view))
                    } else {
                        assigned.push(view.clone())
                    }
                }
                group["store_views"] = Value::Array(assigned);
                if layout == "group" {
                    flat.push(group)
                } else {
                    children.push(group)
                }
            }
            site["store_groups"] = Value::Array(children);
        }
        Ok(match layout.as_str() {
            "nested" => vec![json!({"websites":sites})],
            "website" => sites,
            _ => flat,
        })
    }
}
