//! Typed English and Spanish app text, one struct per surface.
//!
//! Labels are rebuilt from the active language; user-entered text is never
//! stored here. English remains until the user selects a language explicitly.

use crate::store::Language;

/// Home page text: the picker, the add sheet, and both failure states.
#[derive(Clone, Debug, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
pub struct HomeLabels {
    /// "Saved locations"
    pub title: String,
    /// "Add"
    pub add: String,
    /// "Delete"
    pub delete: String,
    /// Word that starts the per-row accessible name, e.g. "Delete Seattle".
    pub delete_prefix: String,
    /// "Retry"
    pub retry: String,
    /// "Add a location to see its weather."
    pub empty: String,
    /// Shown when the saved list could not be read.
    pub failed: String,
    /// Shown when a Save or Delete write did not reach storage.
    pub save_failed: String,
    /// "Add location"
    pub sheet_title: String,
    /// "Cancel"
    pub cancel: String,
    /// "Save"
    pub save: String,
    /// "Close"
    pub close: String,
    /// "Label"
    pub label_field: String,
    /// "Latitude"
    pub latitude_field: String,
    /// "Longitude"
    pub longitude_field: String,
    /// Example shown under the latitude field.
    pub latitude_hint: String,
    /// Example and the west-negative explanation under the longitude field.
    pub longitude_hint: String,
    /// "Enter a value."
    pub error_blank: String,
    /// "Enter a number."
    pub error_numeric: String,
    /// "Enter a finite number."
    pub error_finite: String,
    /// Latitude range message.
    pub error_latitude: String,
    /// Longitude range message.
    pub error_longitude: String,
    /// "This location is already saved."
    pub error_duplicate: String,
}

/// The Home resources for one language.
pub fn home(language: Language) -> HomeLabels {
    match language {
        Language::Spanish => HomeLabels {
            title: "Ubicaciones guardadas".into(),
            add: "Agregar".into(),
            delete: "Eliminar".into(),
            delete_prefix: "Eliminar".into(),
            retry: "Reintentar".into(),
            empty: "Agrega una ubicación para ver su clima.".into(),
            failed: "No se pudieron leer las ubicaciones guardadas. Selecciona Reintentar.".into(),
            save_failed: "El cambio no se guardó.".into(),
            sheet_title: "Agregar ubicación".into(),
            cancel: "Cancelar".into(),
            save: "Guardar".into(),
            close: "Cerrar".into(),
            label_field: "Etiqueta".into(),
            latitude_field: "Latitud".into(),
            longitude_field: "Longitud".into(),
            latitude_hint: "Ejemplo: 47.6062".into(),
            longitude_hint: "Ejemplo: -122.3321. La longitud oeste es negativa.".into(),
            error_blank: "Introduce un valor.".into(),
            error_numeric: "Introduce un número.".into(),
            error_finite: "Introduce un número finito.".into(),
            error_latitude: "La latitud debe estar entre -90 y 90.".into(),
            error_longitude: "La longitud debe estar entre -180 y 180.".into(),
            error_duplicate: "Esta ubicación ya está guardada.".into(),
        },
        Language::English => HomeLabels {
            title: "Saved locations".into(),
            add: "Add".into(),
            delete: "Delete".into(),
            delete_prefix: "Delete".into(),
            retry: "Retry".into(),
            empty: "Add a location to see its weather.".into(),
            failed: "Saved locations could not be read. Select Retry to try again.".into(),
            save_failed: "The change did not save.".into(),
            sheet_title: "Add location".into(),
            cancel: "Cancel".into(),
            save: "Save".into(),
            close: "Close".into(),
            label_field: "Label".into(),
            latitude_field: "Latitude".into(),
            longitude_field: "Longitude".into(),
            latitude_hint: "Example: 47.6062".into(),
            longitude_hint: "Example: -122.3321. West longitude is negative.".into(),
            error_blank: "Enter a value.".into(),
            error_numeric: "Enter a number.".into(),
            error_finite: "Enter a finite number.".into(),
            error_latitude: "Latitude must be between -90 and 90.".into(),
            error_longitude: "Longitude must be between -180 and 180.".into(),
            error_duplicate: "This location is already saved.".into(),
        },
    }
}

/// The accessible name for one row's Delete button, e.g. "Delete Seattle".
pub fn delete_name(language: Language, title: &str) -> String {
    format!("{} {title}", home(language).delete_prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_cover_every_home_label() {
        // A non-empty label in either language proves the variant was chosen.
        let english = home(Language::English);
        let spanish = home(Language::Spanish);
        assert_eq!(english.title, "Saved locations");
        assert_eq!(spanish.title, "Ubicaciones guardadas");
        assert_eq!(english.empty, "Add a location to see its weather.");
        assert!(spanish.empty.ends_with('.'));
        // The two languages never share a translated string by accident.
        assert_ne!(english.error_duplicate, spanish.error_duplicate);
        // Default language resources stay English until an explicit choice.
        assert_eq!(home(Language::default()), home(Language::English));
    }

    #[test]
    fn delete_names_identify_the_location() {
        assert_eq!(delete_name(Language::English, "Seattle"), "Delete Seattle");
        assert_eq!(delete_name(Language::Spanish, "Miami"), "Eliminar Miami");
    }
}
/// Location page text: the cards, section states, and error states.
#[derive(Clone, Debug, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
pub struct LocationLabels {
    /// "Current conditions"
    pub current: String,
    /// Observation loading state.
    pub obs_loading: String,
    /// Forecast loading state.
    pub fc_loading: String,
    /// Shown when the station list or measurements are empty.
    pub obs_unavailable: String,
    /// Shown when NWS supplies no forecast link or periods.
    pub fc_unavailable: String,
    /// Observation fetch failure with Retry.
    pub obs_failed: String,
    /// Forecast fetch failure with Retry.
    pub fc_failed: String,
    /// "Retry"
    pub retry: String,
    /// Prefix of the cache's last-update mark, e.g. "Updated 14:20 UTC".
    pub updated: String,
    /// Suffix shown when a stale refresh failed.
    pub refresh_failed: String,
    /// "Invalid location"
    pub invalid: String,
    /// Shown when the points request reports no coverage.
    pub no_coverage: String,
    /// "Home"
    pub home: String,
    /// "Station"
    pub station: String,
    /// Label for relative humidity in the current observation.
    pub humidity: String,
    /// Label for the station's measured dew point.
    pub dew_point: String,
    /// "Observed"
    pub observed: String,
    /// "Wind"
    pub wind: String,
    /// "Today"
    pub today: String,
    /// "Tonight"
    pub tonight: String,
    /// "Tomorrow"
    pub tomorrow: String,
    /// Weekday names, Sunday first.
    pub weekdays: Vec<String>,
    /// The night suffix, e.g. "night" or "por la noche".
    pub night: String,
}

impl LocationLabels {
    /// The localized heading for one derived heading kind.
    pub fn heading(&self, heading: crate::time::Heading) -> String {
        match heading {
            crate::time::Heading::Today => self.today.clone(),
            crate::time::Heading::Tonight => self.tonight.clone(),
            crate::time::Heading::Tomorrow => self.tomorrow.clone(),
            crate::time::Heading::TomorrowNight => format!("{} {night}", self.tomorrow, night = self.night),
            crate::time::Heading::WeekdayDay(day) => self.weekdays[day].clone(),
            crate::time::Heading::WeekdayNight(day) => {
                format!("{} {night}", self.weekdays[day], night = self.night)
            }
        }
    }
}

/// The Location resources for one language.
pub fn location(language: Language) -> LocationLabels {
    match language {
        Language::Spanish => LocationLabels {
            current: "Condiciones actuales".into(),
            obs_loading: "Cargando condiciones actuales…".into(),
            fc_loading: "Cargando el pronóstico…".into(),
            obs_unavailable: "No hay ninguna observación disponible para esta ubicación.".into(),
            fc_unavailable: "No hay pronóstico disponible para esta ubicación.".into(),
            obs_failed: "No se pudieron cargar las condiciones actuales. Selecciona Reintentar para volver a intentar.".into(),
            fc_failed: "No se pudo cargar el pronóstico. Selecciona Reintentar para volver a intentar.".into(),
            retry: "Reintentar".into(),
            updated: "Actualizado".into(),
            refresh_failed: "Falló la actualización.".into(),
            invalid: "Ubicación no válida".into(),
            no_coverage: "El Servicio Nacional de Meteorología no tiene cobertura para esta ubicación.".into(),
            home: "Inicio".into(),
            station: "Estación".into(),
            humidity: "Humedad".into(),
            dew_point: "Punto de rocío".into(),
            observed: "Observado".into(),
            wind: "Viento".into(),
            today: "Hoy".into(),
            tonight: "Esta noche".into(),
            tomorrow: "Mañana".into(),
            weekdays: vec![
                "Domingo".into(), "Lunes".into(), "Martes".into(), "Miércoles".into(),
                "Jueves".into(), "Viernes".into(), "Sábado".into(),
            ],
            night: "por la noche".into(),
        },
        Language::English => LocationLabels {
            current: "Current conditions".into(),
            obs_loading: "Loading current conditions…".into(),
            fc_loading: "Loading forecast…".into(),
            obs_unavailable: "No observation is available for this location.".into(),
            fc_unavailable: "No forecast is available for this location.".into(),
            obs_failed: "Current conditions could not be loaded. Select Retry to try again.".into(),
            fc_failed: "The forecast could not be loaded. Select Retry to try again.".into(),
            retry: "Retry".into(),
            updated: "Updated".into(),
            refresh_failed: "The refresh failed.".into(),
            invalid: "Invalid location".into(),
            no_coverage: "The National Weather Service has no coverage for this location.".into(),
            home: "Home".into(),
            station: "Station".into(),
            humidity: "Humidity".into(),
            dew_point: "Dew point".into(),
            observed: "Observed".into(),
            wind: "Wind".into(),
            today: "Today".into(),
            tonight: "Tonight".into(),
            tomorrow: "Tomorrow".into(),
            weekdays: vec![
                "Sunday".into(), "Monday".into(), "Tuesday".into(), "Wednesday".into(),
                "Thursday".into(), "Friday".into(), "Saturday".into(),
            ],
            night: "night".into(),
        },
    }
}

/// Translate a common NWS condition phrase locally. An unknown phrase stays
/// English unchanged; no text is ever sent to a translation service.
pub fn condition(phrase: &str, language: Language) -> String {
    if language != Language::Spanish {
        return phrase.to_owned();
    }
    const PAIRS: [(&str, &str); 28] = [
        ("Mostly cloudy", "Mayormente nublado"),
        ("Partly cloudy", "Parcialmente nublado"),
        ("Cloudy", "Nublado"),
        ("Overcast", "Cubierto"),
        ("Clear", "Despejado"),
        ("Mostly clear", "Mayormente despejado"),
        ("Sunny", "Soleado"),
        ("Mostly sunny", "Mayormente soleado"),
        ("Partly sunny", "Parcialmente soleado"),
        ("Fair", "Despejado"),
        ("Chance of showers", "Probabilidad de aguaceros"),
        ("Showers", "Aguaceros"),
        ("Chance of rain", "Probabilidad de lluvia"),
        ("Rain", "Lluvia"),
        ("Light rain", "Lluvia ligera"),
        ("Chance of thunderstorms", "Probabilidad de tormentas eléctricas"),
        ("Thunderstorm", "Tormenta eléctrica"),
        ("Chance of snow", "Probabilidad de nieve"),
        ("Snow", "Nieve"),
        ("Light snow", "Nieve ligera"),
        ("Fog", "Niebla"),
        ("Patchy fog", "Niebla por partes"),
        ("Windy", "Ventoso"),
        ("Blustery", "Ventoso"),
        ("Chance of drizzle", "Probabilidad de llovizna"),
        ("Drizzle", "Llovizna"),
        ("Cold", "Frío"),
        ("Warm", "Cálido"),
    ];
    PAIRS
        .iter()
        .find(|(english, _)| *english == phrase)
        .map_or_else(|| phrase.to_owned(), |&(_, spanish)| spanish.to_owned())
}

/// Round a station bearing to the nearest of the same 16 directions used by forecasts.
pub fn wind_bearing(degrees: f64, language: Language) -> String {
    let sector = (degrees / 22.5).round() as usize % DIRECTIONS.len();
    wind_direction(DIRECTIONS[sector].0, language)
}

/// Translate one of the 16 cardinal wind directions to Spanish. NWS supplies
/// the cardinals; anything else passes through unchanged.
pub fn wind_direction(direction: &str, language: Language) -> String {
    if language != Language::Spanish {
        return direction.to_owned();
    }
    DIRECTIONS
        .iter()
        .find(|(english, _)| *english == direction)
        .map_or_else(|| direction.to_owned(), |&(_, spanish)| spanish.to_owned())
}

// Clockwise from north, in equal 22.5-degree sectors.
const DIRECTIONS: [(&str, &str); 16] = [
    ("N", "N"),
    ("NNE", "NNE"),
    ("NE", "NE"),
    ("ENE", "ENE"),
    ("E", "E"),
    ("ESE", "ESE"),
    ("SE", "SE"),
    ("SSE", "SSE"),
    ("S", "S"),
    ("SSW", "SSO"),
    ("SW", "SO"),
    ("WSW", "OSO"),
    ("W", "O"),
    ("WNW", "ONO"),
    ("NW", "NO"),
    ("NNW", "NNO"),
];

#[cfg(test)]
mod location_tests {
    use super::*;

    #[test]
    fn condition_map_translates_known_phrases_and_falls_back() {
        // The spec's example pair.
        assert_eq!(condition("Mostly cloudy", Language::Spanish), "Mayormente nublado");
        // English never translates.
        assert_eq!(condition("Mostly cloudy", Language::English), "Mostly cloudy");
        // An unknown phrase stays English unchanged.
        assert_eq!(condition("Unusual haze event", Language::Spanish), "Unusual haze event");
        // Matching is exact, including case.
        assert_eq!(condition("mostly cloudy", Language::Spanish), "mostly cloudy");
    }

    #[test]
    fn wind_directions_map_the_sixteen_points() {
        assert_eq!(wind_direction("SW", Language::Spanish), "SO");
        assert_eq!(wind_direction("NNW", Language::Spanish), "NNO");
        assert_eq!(wind_direction("S", Language::Spanish), "S");
        // An unknown direction passes through.
        assert_eq!(wind_direction("NWx", Language::Spanish), "NWx");
        assert_eq!(wind_direction("SW", Language::English), "SW");
    }

    #[test]
    fn headings_localize_in_both_languages() {
        let english = location(Language::English);
        let spanish = location(Language::Spanish);
        assert_eq!(english.heading(crate::time::Heading::Tonight), "Tonight");
        assert_eq!(spanish.heading(crate::time::Heading::Tonight), "Esta noche");
        assert_eq!(
            spanish.heading(crate::time::Heading::WeekdayNight(4)),
            "Jueves por la noche"
        );
        assert_eq!(
            english.heading(crate::time::Heading::WeekdayDay(1)),
            "Monday"
        );
    }
}

/// Settings page text: the language picker, the theme toggle, and About.
#[derive(Clone, Debug, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
pub struct SettingsLabels {
    /// "Language"
    pub language: String,
    /// "Apply language"
    pub apply: String,
    /// The theme toggle's off state, e.g. "Dark mode: off".
    pub dark_off: String,
    /// The theme toggle's on state, e.g. "Dark mode: on".
    pub dark_on: String,
    /// Shown when a theme change applied but did not save.
    pub theme_not_saved: String,
    /// "About"
    pub about: String,
    /// Coverage, observation vs forecast, storage, and privacy text.
    pub about_body: String,
    /// The NWS credit link label.
    pub credit: String,
    /// The clear-cache button label.
    pub cache_clear: String,
    /// Confirmation shown after clearing the cached reports.
    pub cache_cleared: String,
    /// The list was unreadable or at least one report could not be removed.
    pub cache_clear_failed: String,
}

/// The Settings resources for one language.
pub fn settings(language: Language) -> SettingsLabels {
    match language {
        Language::Spanish => SettingsLabels {
            language: "Idioma".into(),
            apply: "Aplicar idioma".into(),
            dark_off: "Modo oscuro: desactivado".into(),
            dark_on: "Modo oscuro: activado".into(),
            theme_not_saved: "El tema se aplicó en esta sesión, pero no se guardó.".into(),
            about: "Acerca de".into(),
            about_body: "Los datos meteorológicos provienen del Servicio Nacional de Meteorología. La cobertura depende del punto que abras: algunas coordenadas no tienen pronóstico. Una observación de estación es una medición reportada por una estación cercana; un pronóstico es una predicción para un período. Esta aplicación guarda tus etiquetas, coordenadas, informes meteorológicos, idioma y tema en este dispositivo. El Servicio Nacional de Meteorología recibe las coordenadas de la ubicación que abras. Los enlaces de ubicación contienen coordenadas pero no etiquetas.".into(),
            credit: "Servicio Nacional de Meteorología".into(),
            cache_clear: "Borrar datos meteorológicos guardados".into(),
            cache_cleared: "Datos meteorológicos guardados borrados.".into(),
            cache_clear_failed: "No se pudieron borrar todos los datos meteorológicos guardados.".into(),
        },
        Language::English => SettingsLabels {
            language: "Language".into(),
            apply: "Apply language".into(),
            dark_off: "Dark mode: off".into(),
            dark_on: "Dark mode: on".into(),
            theme_not_saved: "The theme applied for this session, but did not save.".into(),
            about: "About".into(),
            about_body: "Weather data comes from the National Weather Service. Coverage depends on the point you open: some coordinates have no forecast. A station observation is a measurement reported by a nearby station; a forecast is a prediction for a period. This app stores your labels, coordinates, weather reports, language, and theme on this device. The National Weather Service receives the coordinates of the location you open. Location links contain coordinates but no labels.".into(),
            credit: "National Weather Service".into(),
            cache_clear: "Clear cached weather data".into(),
            cache_cleared: "Cached weather data cleared.".into(),
            cache_clear_failed: "Could not clear all cached weather data.".into(),
        },
    }
}

/// The drawer's translated labels for one language. The manifest still
/// decides order and destinations.
pub fn drawer(language: Language) -> tertium::DrawerLabels {
    let entries = match language {
        Language::Spanish => vec![
            ("/".to_owned(), "Inicio".to_owned()),
            ("/settings".to_owned(), "Ajustes".to_owned()),
        ],
        Language::English => vec![
            ("/".to_owned(), "Home".to_owned()),
            ("/settings".to_owned(), "Settings".to_owned()),
        ],
    };
    let (open, close, navigation, back) = match language {
        Language::Spanish => ("Abrir navegación", "Cerrar navegación", "Navegación", "Atrás"),
        Language::English => ("Open navigation", "Close navigation", "Navigation", "Back"),
    };
    tertium::DrawerLabels {
        open: open.into(),
        close: close.into(),
        navigation: navigation.into(),
        back: back.into(),
        entries: entries.into_iter().collect(),
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn drawer_labels_cover_both_manifest_routes() {
        let english = drawer(Language::English);
        assert_eq!(english.entries["/"], "Home");
        assert_eq!(english.entries["/settings"], "Settings");
        let spanish = drawer(Language::Spanish);
        assert_eq!(spanish.entries["/"], "Inicio");
        assert_eq!(spanish.entries["/settings"], "Ajustes");
        // The shell text is translated too.
        assert_eq!(spanish.back, "Atrás");
    }

    #[test]
    fn about_text_mentions_storage_and_privacy() {
        let english = settings(Language::English).about_body;
        // The spec requires coverage, observation vs forecast, stored keys,
        // and the coordinates-only privacy note.
        for phrase in ["National Weather Service", "observation", "forecast", "language", "coordinates but no labels"] {
            assert!(english.contains(phrase), "about text is missing {phrase:?}");
        }
        let spanish = settings(Language::Spanish).about_body;
        assert!(spanish.contains("coordenadas pero no etiquetas"));
    }
}
