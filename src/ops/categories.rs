use super::*;

impl<T: Transport> Runner<'_, '_, T> {
    pub(super) fn categories(&mut self, p: &Params) -> Result<Vec<Value>> {
        let op = p.operation.value;
        let result = match op {
            "category.list" => return self.search("V1/categories/list", p, p.criteria()?, &[]),
            "category.tree" => {
                let mut query = vec![];
                for key in ["rootCategoryId", "depth"] {
                    if p.text(key)?.is_some() {
                        query.push((key.into(), p.uint(key, 0, 1, u32::MAX.into())?.to_string()));
                    }
                }
                self.client.get("V1/categories", &query)?
            }
            "category.get" => return self.get_by_id("V1/categories", p),
            "category.delete" => return self.delete("V1/categories", p),
            "category.create" | "category.update" => {
                let mut category = p.json_object("data", "Category")?;
                if op == "category.create" {
                    self.client
                        .post("V1/categories", &json!({"category":category}))?
                } else {
                    let id = p.required("id", "Category ID")?;
                    category.insert("id".into(), id_value(&id));
                    self.client.put(
                        &format!("V1/categories/{}", encode_component(&id)),
                        &json!({"category":category}),
                    )?
                }
            }
            "category.move" => {
                let id = p.segment("id", "Category ID")?;
                p.required("parentId", "New parent ID")?;
                let mut body = json!({"parentId":p.uint("parentId",0,1,u32::MAX.into())?});
                if p.text("afterId")?.is_some() {
                    body["afterId"] = json!(p.uint("afterId", 0, 0, u32::MAX.into())?);
                }
                self.client
                    .put(&format!("V1/categories/{id}/move"), &body)?
            }
            "category.products"
            | "category.assignProduct"
            | "category.updateProduct"
            | "category.removeProduct" => {
                let id = p.required("id", "Category ID")?;
                let path = format!("V1/categories/{}/products", encode_component(&id));
                match op {
                    "category.products" => return self.simple_list(&path, p, "value"),
                    "category.removeProduct" => self
                        .client
                        .delete(&format!("{path}/{}", p.segment("sku", "SKU")?))?,
                    _ => {
                        let body = json!({"productLink":{
                            "category_id":id_value(&id),"sku":p.required("sku","SKU")?,
                            "position":p.uint("position",0,0,i32::MAX as u64)?
                        }});
                        if op == "category.assignProduct" {
                            self.client.post(&path, &body)?
                        } else {
                            self.client.put(&path, &body)?
                        }
                    }
                }
            }
            "categoryAttribute.list" => {
                return self.search("V1/categories/attributes", p, p.criteria()?, &[]);
            }
            "categoryAttribute.get" | "categoryAttribute.options" => {
                let path = format!(
                    "V1/categories/attributes/{}",
                    p.segment("attributeCode", "Attribute code")?
                );
                if op == "categoryAttribute.options" {
                    return self.simple_list(&format!("{path}/options"), p, "value");
                }
                self.client.get(&path, &[])?
            }
            _ => return Err(Error::Config(format!("Unsupported operation {op}"))),
        };
        Ok(emit(result, OutputMode::Raw, "result"))
    }
}
