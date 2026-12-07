use serde::Serialize;

/// The widget texts of one locale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Messages {
    pub redirecting_to: &'static str,
    pub close: &'static str,
    pub close_title: &'static str,
    pub we_are_available: &'static str,
    pub online: &'static str,
    pub icon_alt: &'static str,
    pub offline: &'static str,
}

const fn m(t: [&'static str; 7]) -> Messages {
    Messages {
        redirecting_to: t[0],
        close: t[1],
        close_title: t[2],
        we_are_available: t[3],
        online: t[4],
        icon_alt: t[5],
        offline: t[6],
    }
}

/// The bundled translations (the PHP package's `lang/` files).
pub static LOCALES: &[(&str, Messages)] = &[
    (
        "ar",
        m([
            "إعادة التوجيه إلى",
            "إغلاق",
            "إغلاق الدعم",
            "نحن متاحون",
            "متصل",
            "أيقونة واتساب",
            "غير متصل",
        ]),
    ),
    (
        "cs",
        m([
            "Přesměrování na",
            "Zavřít",
            "Zavřít podporu",
            "Jsme k dispozici",
            "Online",
            "Ikona WhatsApp",
            "Offline",
        ]),
    ),
    (
        "de",
        m([
            "Weiterleitung zu",
            "Schließen",
            "Support schließen",
            "Wir sind erreichbar",
            "Online",
            "WhatsApp-Symbol",
            "Offline",
        ]),
    ),
    (
        "en",
        m([
            "Redirecting to",
            "Close",
            "Close Support",
            "We are available",
            "Online",
            "WhatsApp icon",
            "Offline",
        ]),
    ),
    (
        "es",
        m([
            "Redirigiendo a",
            "Cerrar",
            "Cerrar Soporte",
            "Estamos disponibles",
            "En línea",
            "Icono de WhatsApp",
            "Desconectado",
        ]),
    ),
    (
        "fa",
        m([
            "درحال انتقال به",
            "بستن",
            "بستن پشتیبانی",
            "ما در دسترس هستیم",
            "آنلاین",
            "آیکون واتس‌اپ",
            "آفلاین",
        ]),
    ),
    (
        "fr",
        m([
            "Redirection vers",
            "Fermer",
            "Fermer le support",
            "Nous sommes disponibles",
            "En ligne",
            "Icône WhatsApp",
            "Hors ligne",
        ]),
    ),
    (
        "he",
        m([
            "מפנה אל",
            "סגור",
            "סגור תמיכה",
            "אנחנו זמינים",
            "מחובר",
            "סמל וואטסאפ",
            "לא מחובר",
        ]),
    ),
    (
        "id",
        m([
            "Mengarahkan ke",
            "Tutup",
            "Tutup Dukungan",
            "Kami tersedia",
            "Online",
            "Ikon WhatsApp",
            "Offline",
        ]),
    ),
    (
        "it",
        m([
            "Reindirizzamento a",
            "Chiudi",
            "Chiudi Supporto",
            "Siamo disponibili",
            "Online",
            "Icona WhatsApp",
            "Offline",
        ]),
    ),
    (
        "ja",
        m([
            "リダイレクト先",
            "閉じる",
            "サポートを閉じる",
            "対応可能です",
            "オンライン",
            "WhatsAppアイコン",
            "オフライン",
        ]),
    ),
    (
        "nl",
        m([
            "Doorsturen naar",
            "Sluiten",
            "Ondersteuning sluiten",
            "Wij zijn beschikbaar",
            "Online",
            "WhatsApp-icoon",
            "Offline",
        ]),
    ),
    (
        "pl",
        m([
            "Przekierowanie do",
            "Zamknij",
            "Zamknij wsparcie",
            "Jesteśmy dostępni",
            "Online",
            "Ikona WhatsApp",
            "Offline",
        ]),
    ),
    (
        "pt",
        m([
            "Redirecionando para",
            "Fechar",
            "Fechar Suporte",
            "Estamos disponíveis",
            "Online",
            "Ícone do WhatsApp",
            "Offline",
        ]),
    ),
    (
        "pt_BR",
        m([
            "Redirecionando para",
            "Fechar",
            "Fechar Suporte",
            "Estamos disponíveis",
            "Online",
            "Ícone do WhatsApp",
            "Offline",
        ]),
    ),
    (
        "pt_PT",
        m([
            "A redirecionar para",
            "Fechar",
            "Fechar Suporte",
            "Estamos disponíveis",
            "Online",
            "Ícone do WhatsApp",
            "Offline",
        ]),
    ),
    (
        "sk",
        m([
            "Presmerovanie na",
            "Zavrieť",
            "Zavrieť podporu",
            "Sme k dispozícii",
            "Online",
            "Ikona WhatsApp",
            "Offline",
        ]),
    ),
    (
        "tr",
        m([
            "Şuraya yönlendiriliyor",
            "Kapat",
            "Desteği Kapat",
            "Müsaitiz",
            "Çevrimiçi",
            "WhatsApp simgesi",
            "Çevrimdışı",
        ]),
    ),
];

fn find(locale: &str) -> Option<&'static Messages> {
    LOCALES
        .iter()
        .find(|(code, _)| *code == locale)
        .map(|(_, m)| m)
}

/// The texts of `locale` (`pt-BR` and `pt_BR` alike), falling back to its language
/// (`pt_BR` → `pt`), then to `en`.
#[must_use]
pub fn translate(locale: &str) -> &'static Messages {
    let locale = locale.replace('-', "_");
    find(&locale)
        .or_else(|| find(locale.split('_').next().unwrap_or_default()))
        .or_else(|| find("en"))
        .expect("en is bundled")
}

#[cfg(test)]
mod tests {
    use super::translate;

    #[test]
    fn falls_back_to_language_then_en() {
        for (locale, want) in [
            ("pt_BR", "Fechar"),
            ("pt-PT", "Fechar"),
            ("fr_CA", "Fermer"),
            ("xx", "Close"),
            ("", "Close"),
        ] {
            assert_eq!(translate(locale).close, want, "{locale}");
        }
        assert_eq!(translate("pt-PT").redirecting_to, "A redirecionar para");
    }
}
