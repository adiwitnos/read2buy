use askama::Template;

#[derive(Debug, Clone)]
pub struct AdminNavItem {
    pub group: String,
    pub label: String,
    pub href: String,
    pub active: bool,
    pub badge: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AdminStatCard {
    pub label: String,
    pub value: String,
    pub hint: String,
    pub accent_class: &'static str,
}

#[derive(Debug, Clone)]
pub struct AdminChart {
    pub id: String,
    pub heading: String,
    pub chart_type: &'static str,
    pub labels_json: String,
    pub dataset_label: String,
    pub data_json: String,
    pub colors_json: String,
}

impl AdminChart {
    pub fn line(
        id: impl Into<String>,
        heading: impl Into<String>,
        dataset_label: impl Into<String>,
        labels: &[String],
        data: &[i64],
        stroke_color: &str,
    ) -> Self {
        Self {
            id: id.into(),
            heading: heading.into(),
            chart_type: "line",
            labels_json: serde_json::to_string(labels).unwrap_or_else(|_| "[]".into()),
            dataset_label: dataset_label.into(),
            data_json: serde_json::to_string(data).unwrap_or_else(|_| "[]".into()),
            colors_json: serde_json::to_string(&[stroke_color]).unwrap_or_else(|_| "[\"#be123c\"]".into()),
        }
    }

    pub fn bar(
        id: impl Into<String>,
        heading: impl Into<String>,
        dataset_label: impl Into<String>,
        labels: &[String],
        data: &[i64],
        colors: &[&str],
    ) -> Self {
        Self {
            id: id.into(),
            heading: heading.into(),
            chart_type: "bar",
            labels_json: serde_json::to_string(labels).unwrap_or_else(|_| "[]".into()),
            dataset_label: dataset_label.into(),
            data_json: serde_json::to_string(data).unwrap_or_else(|_| "[]".into()),
            colors_json: serde_json::to_string(colors).unwrap_or_else(|_| "[\"#be123c\"]".into()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AdminRowAction {
    pub label: String,
    pub action_url: String,
    pub btn_class: &'static str,
}

#[derive(Debug, Clone)]
pub struct AdminRowLink {
    pub label: String,
    pub href: String,
    pub btn_class: &'static str,
}

#[derive(Debug, Clone)]
pub struct AdminRow {
    pub cells: Vec<String>,
    pub links: Vec<AdminRowLink>,
    pub actions: Vec<AdminRowAction>,
}

#[derive(Debug, Clone)]
pub struct AdminColumn {
    pub label: String,
    pub sort_key: Option<String>,
}

impl AdminColumn {
    pub fn plain(label: impl Into<String>) -> Self {
        Self { label: label.into(), sort_key: None }
    }

    pub fn sortable(label: impl Into<String>, key: impl Into<String>) -> Self {
        Self { label: label.into(), sort_key: Some(key.into()) }
    }
}

#[derive(Debug, Clone)]
pub struct AdminFilter {
    pub name: String,
    pub label: String,
    pub value: String,
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct AdminPagination {
    pub page: u64,
    pub total_pages: u64,
    pub total_items: u64,
    pub prev_href: Option<String>,
    pub next_href: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AdminField {
    pub tab: String,
    pub col_span: u8,
    pub name: String,
    pub label: String,
    pub field_type: &'static str,
    pub value: String,
    pub placeholder: String,
    pub help_text: String,
    pub options: Vec<(String, String)>,
    pub required: bool,
    pub readonly: bool,
}

impl AdminField {
    pub fn simple(
        name: impl Into<String>,
        label: impl Into<String>,
        field_type: &'static str,
        value: impl Into<String>,
        required: bool,
    ) -> Self {
        Self {
            tab: String::new(),
            col_span: 2,
            name: name.into(),
            label: label.into(),
            field_type,
            value: value.into(),
            placeholder: String::new(),
            help_text: String::new(),
            options: vec![],
            required,
            readonly: false,
        }
    }

    pub fn select(
        name: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
        options: Vec<(String, String)>,
        required: bool,
    ) -> Self {
        Self {
            field_type: "select",
            options,
            ..Self::simple(name, label, "select", value, required)
        }
    }
}

#[derive(Template)]
#[template(path = "admin_layout.html")]
pub struct AdminLayoutTemplate {
    pub site_name: String,
    pub admin_email: String,
    pub csrf_token: String,
    pub page_title: String,
    pub page_subtitle: String,
    pub nav_items: Vec<AdminNavItem>,
    pub stats: Vec<AdminStatCard>,
    pub charts: Vec<AdminChart>,
    pub create_cta: Option<(String, String)>,
    pub header_actions: Vec<AdminRowAction>,
    pub flash_status: Option<String>,
    pub content_html: String,
}

#[derive(Template)]
#[template(path = "admin_table.html")]
pub struct AdminTableTemplate {
    pub base_url: String,
    pub search_query: String,
    pub search_placeholder: String,
    pub filters: Vec<AdminFilter>,
    pub columns: Vec<AdminColumn>,
    pub sort_by: String,
    pub sort_dir: String,
    pub rows: Vec<AdminRow>,
    pub csrf_token: String,
    pub pagination: Option<AdminPagination>,
}

#[derive(Template)]
#[template(path = "admin_form.html")]
pub struct AdminFormTemplate {
    pub action_url: String,
    pub csrf_token: String,
    pub cancel_href: Option<String>,
    pub submit_label: String,
    pub tabs: Vec<String>,
    pub fields: Vec<AdminField>,
}

pub fn render_table(tpl: &AdminTableTemplate) -> Result<String, askama::Error> {
    tpl.render()
}

pub fn render_form(tpl: &AdminFormTemplate) -> Result<String, askama::Error> {
    tpl.render()
}

pub fn render_layout(tpl: &AdminLayoutTemplate) -> Result<String, askama::Error> {
    tpl.render()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_admin_table_form_charts_and_layout() {
        let table = render_table(&AdminTableTemplate {
            base_url: "/admin/users".into(),
            search_query: "budi".into(),
            search_placeholder: "Cari nama atau email...".into(),
            filters: vec![AdminFilter {
                name: "role".into(),
                label: "Role".into(),
                value: "Anggota".into(),
                options: vec![("Anggota".into(), "Anggota".into())],
            }],
            columns: vec![AdminColumn::sortable("ID", "id"), AdminColumn::sortable("Nama", "name")],
            sort_by: "id".into(),
            sort_dir: "desc".into(),
            rows: vec![AdminRow {
                cells: vec!["1".into(), "Budi".into()],
                links: vec![AdminRowLink { label: "Ubah".into(), href: "/admin/users/1/edit".into(), btn_class: "bg-slate-100 text-slate-700" }],
                actions: vec![],
            }],
            csrf_token: "tok".into(),
            pagination: Some(AdminPagination {
                page: 1,
                total_pages: 2,
                total_items: 25,
                prev_href: None,
                next_href: Some("/admin/users?page=2".into()),
            }),
        })
        .unwrap();
        assert!(table.contains("Budi"));
        assert!(table.contains("25 data"));

        let form = render_form(&AdminFormTemplate {
            action_url: "/admin/blog-posts/create".into(),
            csrf_token: "tok".into(),
            cancel_href: Some("/admin/blog-posts".into()),
            submit_label: "Simpan".into(),
            tabs: vec!["Konten".into(), "AEO".into()],
            fields: vec![
                AdminField { tab: "Konten".into(), ..AdminField::simple("title", "Judul", "text", "Tes", true) },
                AdminField { tab: "AEO".into(), ..AdminField::simple("faq_json", "FAQ", "repeater_qa", "[]", false) },
            ],
        })
        .unwrap();
        assert!(form.contains("repeater_qa") || form.contains("faq_json"));

        let page = render_layout(&AdminLayoutTemplate {
            site_name: "BursaJodoh".into(),
            admin_email: "admin@bursajodoh.com".into(),
            csrf_token: "tok".into(),
            page_title: "Users".into(),
            page_subtitle: "".into(),
            nav_items: vec![AdminNavItem {
                group: "Utama".into(),
                label: "Dashboard".into(),
                href: "/admin".into(),
                active: true,
                badge: Some("3".into()),
            }],
            stats: vec![AdminStatCard {
                label: "Total".into(),
                value: "10".into(),
                hint: "ok".into(),
                accent_class: "border-l-rose-600",
            }],
            charts: vec![AdminChart::line("c1", "Tren", "Users", &["Jan".into()], &[5], "#be123c")],
            create_cta: None,
            header_actions: vec![],
            flash_status: None,
            content_html: format!("{table}{form}"),
        })
        .unwrap();
        assert!(page.contains("BursaJodoh Admin"));
        assert!(page.contains("chart.js"));
    }
}
