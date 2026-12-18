use std::sync::RwLock;

use crate::domain::validate::ValidationStatus;
use crate::presentation::state::Tool;

/// UI language. English default; Arabic (`ar`) with RTL layout and visual shaping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ar,
}

static LANG: RwLock<Lang> = RwLock::new(Lang::En);

pub fn set_lang(lang: Lang) {
    *LANG.write().unwrap_or_else(|e| e.into_inner()) = lang;
}

pub fn lang() -> Lang {
    *LANG.read().unwrap_or_else(|e| e.into_inner())
}

pub fn is_ar() -> bool {
    lang() == Lang::Ar
}

/// Pick the active-language string. New UI strings should use this.
pub fn tr(en: &'static str, ar: &'static str) -> String {
    if is_ar() {
        crate::presentation::arabic_shape::visual(ar)
    } else {
        en.to_string()
    }
}

/// Shape dynamic text containing Arabic when Arabic mode is active.
pub fn shape_if_ar(text: &str) -> String {
    if is_ar() {
        crate::presentation::arabic_shape::visual(text)
    } else {
        text.to_string()
    }
}

pub fn section_title(section: &str) -> String {
    match section {
        "EDIT & ORGANIZE" => tr("EDIT & ORGANIZE", "تحرير وتنظيم"),
        "PROTECT & OPTIMIZE" => tr("PROTECT & OPTIMIZE", "حماية وتحسين"),
        "INSPECT" => tr("INSPECT", "فحص وتحليل"),
        "SYSTEM" => tr("SYSTEM", "النظام"),
        _ => tr("TOOLS", "الأدوات"),
    }
}

pub fn validation_status(status: ValidationStatus) -> String {
    match status {
        ValidationStatus::Clean => tr("No problems found", "لم يتم العثور على مشاكل"),
        ValidationStatus::Warnings => tr("Valid, with warnings", "صالح مع وجود تحذيرات"),
        ValidationStatus::Errors => tr("Problems found", "تم العثور على مشاكل"),
    }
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
        Tool::Overlay => "التراكب والختم",
        Tool::Rotate => "تدوير PDF",
        Tool::Render => "التحويل والاستخراج",
        Tool::Encrypt => "تشفير PDF",
        Tool::Decrypt => "فك تشفير PDF",
        Tool::Optimize => "تحسين PDF",
        Tool::Info => "معلومات PDF",
        Tool::Validate => "التحقق من PDF",
        Tool::DeepInspect => "فحص معمّق",
        Tool::Metadata => "البيانات الوصفية والتسميات",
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
        Tool::Split => "تقسيم PDF إلى صفحات منفردة أو مجموعات.",
        Tool::Extract => "حفظ صفحات محددة في ملف جديد.",
        Tool::Organize => "استخراج الصفحات أو إعادة ترتيبها أو حذفها.",
        Tool::Attachments => "إضافة ملفات إلى PDF أو عرضها أو استخراجها.",
        Tool::Overlay => "ختم صفحات ملف فوق أو تحت مستند آخر.",
        Tool::Rotate => "تدوير الصفحات بمقدار 90 أو 180 أو 270 درجة.",
        Tool::Render => "تحويل الصفحات إلى صور واستخراج النص أو الصور المدمجة.",
        Tool::Encrypt => "حماية PDF بتشفير AES-256 القوي.",
        Tool::Decrypt => "إزالة كلمة المرور من PDF يمكنك فتحه.",
        Tool::Optimize => "حجم أصغر وفتح أسرع عبر إعادة هيكلة PDF.",
        Tool::Info => "فحص الصفحات والإصدار وحالة التشفير.",
        Tool::Validate => "التحقق من سلامة بنية PDF.",
        Tool::DeepInspect => "فحص بنية PDF الداخلية أو تصديره بتنسيق QDF.",
        Tool::Metadata => "تحرير تفاصيل المستند وأرقام الصفحات التي يراها القارئ.",
        Tool::Settings => "موقع QPDF وتفضيلات التطبيق والمظهر.",
    })
}
