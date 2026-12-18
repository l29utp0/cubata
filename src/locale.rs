#[derive(Debug)]
pub struct Locale {
    pub tag: String,
    pub previous: String,
    pub home: String,
    pub next: String,
    pub more_posts: String,
    pub months: [String; 12],
}

impl Locale {
    pub fn english() -> Self {
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        Self {
            tag: "en".to_string(),
            previous: "« Previous".to_string(),
            home: "Home".to_string(),
            next: "Next »".to_string(),
            more_posts: "» more posts".to_string(),
            months: MONTHS.map(str::to_string),
        }
    }

    pub fn spanish() -> Self {
        const MONTHS: [&str; 12] = [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ];
        Self {
            tag: "es".to_string(),
            previous: "« Anterior".to_string(),
            home: "Inicio".to_string(),
            next: "Siguiente »".to_string(),
            more_posts: "» más publicaciones".to_string(),
            months: MONTHS.map(str::to_string),
        }
    }

    pub fn portuguese() -> Self {
        const MONTHS: [&str; 12] = [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ];
        Self {
            tag: "pt".to_string(),
            previous: "« Anterior".to_string(),
            home: "Início".to_string(),
            next: "Próximo »".to_string(),
            more_posts: "» mais publicações".to_string(),
            months: MONTHS.map(str::to_string),
        }
    }
}

/// Select the locale for `--lang=<tag>`. English is the default, and unknown
/// tags warn and build in English.
pub fn load(requested: Option<&str>) -> Locale {
    match requested {
        None | Some("en") => Locale::english(),
        Some("es") => Locale::spanish(),
        Some("pt") => Locale::portuguese(),
        Some(tag) => {
            println!("WARNING: Unknown --lang value '{tag}'; building in English.");
            Locale::english()
        }
    }
}
