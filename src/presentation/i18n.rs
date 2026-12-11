use std::sync::RwLock;

use crate::presentation::state::Tool;

/// UI language. English default; Arabic prepared (`ar`) with RTL shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ar,
}

static LANG: RwLock<Lang> = RwLock::new(Lang::En);

pub fn set_lang(lang: Lang) {
    *LANG.write().unwrap() = lang;
}

pub fn lang() -> Lang {
    *LANG.read().unwrap()
}

pub fn is_ar() -> bool {
    lang() == Lang::Ar
}

/// Pick the active-language string. New UI strings should use this.
pub fn tr(en: &'static str, ar: &'static str) -> String {
    if is_ar() { crate::presentation::arabic_shape::visual(ar) } else { en.to_string() }
}

pub fn tool_title(tool: Tool) -> String {
    if !is_ar() {
        return tool.title().to_string();
    }
    crate::presentation::arabic_shape::visual(match tool {
        Tool::Home => "الرئيسية",
        Tool::Merge => "دمج PDF",
        Tool::Split => "تقسيم PDF",
        Tool::Extract => "استخراج الصفحات",
        Tool::Organize => "تنظيم الصفحات",
        Tool::Attachments => "المرفقات",
        Tool::Overlay => "التراكب",
        Tool::Rotate => "تدوير PDF",
        Tool::Encrypt => "تشفير PDF",
        Tool::Decrypt => "فك تشفير PDF",
        Tool::Optimize => "تحسين PDF",
        Tool::Info => "معلومات PDF",
        Tool::Validate => "التحقق من PDF",
        Tool::DeepInspect => "فحص معمق",
        Tool::Settings => "الإعدادات",
    })
}

pub fn tool_description(tool: Tool) -> String {
    if !is_ar() {
        return tool.description().to_string();
    }
    crate::presentation::arabic_shape::visual(match tool {
        Tool::Home => "كل أدوات PDF في مكان واحد.",
        Tool::Merge => "دمج عدة ملفات PDF في ملف واحد.",
        Tool::Split => "تقسيم PDF إلي صفحات منفردة أو مجموعات.",
        Tool::Extract => "حفظ صفحات محددة في ملف جديد.",
        Tool::Organize => "استخراج الصفحات أو إعادة ترتيبها أو حذفها.",
        Tool::Attachments => "تضمين ملفات واستخراجها.",
        Tool::Overlay => "ختم صفحات ملف فوقه.",
        Tool::Rotate => "تدوير صفحات بمقدار 90 أو 180 أو 270 درجة.",
        Tool::Encrypt => "حماية PDF بتشفير AES-256.",
        Tool::Decrypt => "إزالة كلمة المرور من PDF يمكنك فتحه.",
        Tool::Optimize => "تحسين الحجم والسرعة بشكل هيكلي.",
        Tool::Info => "فحص الصفحات والإصدار وحالة التشفير.",
        Tool::Validate => "التحقق من سلامة بنية PDF.",
        Tool::DeepInspect => "فحص الأجسام والجداول والتدفقات وتصدير QDF.",
        Tool::Settings => "موقع QPDF وتفضيلات التطبيق.",
    })
}
