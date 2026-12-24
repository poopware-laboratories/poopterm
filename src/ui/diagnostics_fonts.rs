//! The Diagnostics page's Fonts section: the terminal's primary font, the
//! configured fallbacks, and the installed fonts loaded on demand since.
//! Names come from the font loaders; the page and the report only format
//! them.
use crate::warnings::clean;

/// The fonts the terminal was loaded with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fonts {
	pub primary: String,
	pub fallbacks: Vec<String>,
	/// Installed fonts loaded since, as characters needed them.
	pub system: Vec<String>,
}

/// The section's fonts, with control characters removed from every name.
pub(crate) fn fonts(primary: &str, fallbacks: &[String], system: &[String]) -> Fonts {
	let names = |names: &[String]| names.iter().map(|name| clean(name)).collect();
	Fonts {
		primary: clean(primary),
		fallbacks: names(fallbacks),
		system: names(system),
	}
}

/// The report's rows: the primary, then the fallbacks and the installed
/// fonts loaded, each "None" when there is none. Empty when nothing was
/// loaded at all.
pub(crate) fn rows(fonts: &Fonts) -> Vec<(&'static str, String)> {
	if fonts.primary.is_empty() {
		return Vec::new();
	}
	vec![
		("Primary", fonts.primary.clone()),
		("Fallbacks", list(&fonts.fallbacks)),
		("System loaded", list(&fonts.system)),
	]
}

/// Names joined for one row, or "None".
fn list(names: &[String]) -> String {
	if names.is_empty() {
		"None".into()
	} else {
		names.join(", ")
	}
}

#[cfg(test)]
#[path = "diagnostics_fonts_property_tests.rs"]
mod property_tests;
#[cfg(test)]
#[path = "diagnostics_fonts_tests.rs"]
mod tests;
