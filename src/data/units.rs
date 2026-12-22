// SPDX-License-Identifier: GPL-3.0-only
//! The converter's categories and units (Units.kt). Most units are a plain factor to their
//! category's base unit (exact decimal maths); temperature, speed in km/h and knots, and fuel use
//! have their own formulas. Factors are exact where a definition exists (inch = 0.0254 m...).

use std::sync::OnceLock;

use super::dec::{d, Dec};
use crate::i18n::t;

#[derive(Clone, Debug)]
enum Conv {
    Factor(Dec),
    Same,
    Fahrenheit,
    Kelvin,
    KmH,
    Knot,
    /// k ÷ x both ways (fuel use against L/100 km).
    Inverse(Dec),
}

#[derive(Clone, Debug)]
pub struct ConvUnit {
    pub id: &'static str,
    pub name: &'static str,
    /// The short symbol: "km", "°C", "GiB". Not translated.
    pub symbol: &'static str,
    conv: Conv,
}

impl ConvUnit {
    fn to_base(&self, v: &Dec) -> Option<Dec> {
        Some(match &self.conv {
            Conv::Factor(f) => v.mul_mc(f),
            Conv::Same => v.clone(),
            Conv::Fahrenheit => v.sub(&Dec::int(32)).mul(&Dec::int(5)).div34(&Dec::int(9))?,
            Conv::Kelvin => v.sub(&d("273.15")),
            Conv::KmH => v.div34(&d("3.6"))?,
            Conv::Knot => v.mul(&Dec::int(1852)).div34(&Dec::int(3600))?,
            Conv::Inverse(k) => k.div34(v)?,
        })
    }
    fn from_base(&self, v: &Dec) -> Option<Dec> {
        Some(match &self.conv {
            Conv::Factor(f) => v.div34(f)?,
            Conv::Same => v.clone(),
            Conv::Fahrenheit => v.mul(&Dec::int(9)).div34(&Dec::int(5))?.add(&Dec::int(32)),
            Conv::Kelvin => v.add(&d("273.15")),
            Conv::KmH => v.mul(&d("3.6")),
            Conv::Knot => v.mul(&Dec::int(3600)).div34(&Dec::int(1852))?,
            Conv::Inverse(k) => k.div34(v)?,
        })
    }
}

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    pub units: Vec<ConvUnit>,
    pub default_from: &'static str,
    pub default_to: &'static str,
}

impl Category {
    pub fn unit(&self, id: &str) -> Option<&ConvUnit> {
        self.units.iter().find(|u| u.id == id)
    }

    /// [value] in [from] converted to [to]; None when there's no answer (0 km/L as L/100 km).
    pub fn convert(&self, value: &Dec, from: &ConvUnit, to: &ConvUnit) -> Option<Dec> {
        if from.id == to.id {
            return Some(value.clone());
        }
        to.from_base(&from.to_base(value)?)
    }
}

fn fu(id: &'static str, name: &'static str, symbol: &'static str, factor: &str) -> ConvUnit {
    ConvUnit { id, name, symbol, conv: Conv::Factor(d(factor)) }
}

fn u(id: &'static str, name: &'static str, symbol: &'static str, conv: Conv) -> ConvUnit {
    ConvUnit { id, name, symbol, conv }
}

fn cat(id: &'static str, name: &'static str, units: Vec<ConvUnit>, from: &'static str, to: &'static str) -> Category {
    Category { id, name, units, default_from: from, default_to: to }
}

fn build() -> Vec<Category> {
    vec![
        cat("length", t("Length"), vec![
            fu("mm", t("Millimetre"), "mm", "0.001"),
            fu("cm", t("Centimetre"), "cm", "0.01"),
            fu("m", t("Metre"), "m", "1"),
            fu("km", t("Kilometre"), "km", "1000"),
            fu("in", t("Inch"), "in", "0.0254"),
            fu("ft", t("Foot"), "ft", "0.3048"),
            fu("yd", t("Yard"), "yd", "0.9144"),
            fu("mi", t("Mile"), "mi", "1609.344"),
            fu("nmi", t("Nautical mile"), "nmi", "1852"),
        ], "cm", "in"),
        cat("mass", t("Weight"), vec![
            fu("mg", t("Milligram"), "mg", "0.000001"),
            fu("g", t("Gram"), "g", "0.001"),
            fu("kg", t("Kilogram"), "kg", "1"),
            fu("t", t("Tonne"), "t", "1000"),
            fu("ct", t("Carat"), "ct", "0.0002"),
            fu("oz", t("Ounce"), "oz", "0.028349523125"),
            fu("lb", t("Pound"), "lb", "0.45359237"),
            fu("st", t("Stone"), "st", "6.35029318"),
        ], "kg", "lb"),
        cat("volume", t("Volume"), vec![
            fu("ml", t("Millilitre"), "mL", "0.001"),
            fu("cl", t("Centilitre"), "cL", "0.01"),
            fu("dl", t("Decilitre"), "dL", "0.1"),
            fu("l", t("Litre"), "L", "1"),
            fu("m3", t("Cubic metre"), "m³", "1000"),
            fu("tsp", t("Teaspoon (US)"), "tsp", "0.00492892159375"),
            fu("tbsp", t("Tablespoon (US)"), "tbsp", "0.01478676478125"),
            fu("floz", t("Fluid ounce (US)"), "fl oz", "0.0295735295625"),
            fu("cup", t("Cup (US)"), "cup", "0.2365882365"),
            fu("pt", t("Pint (US)"), "pt", "0.473176473"),
            fu("gal", t("Gallon (US)"), "gal", "3.785411784"),
            fu("ptuk", t("Pint (UK)"), "pt (UK)", "0.56826125"),
            fu("galuk", t("Gallon (UK)"), "gal (UK)", "4.54609"),
            fu("in3", t("Cubic inch"), "in³", "0.016387064"),
            fu("ft3", t("Cubic foot"), "ft³", "28.316846592"),
        ], "l", "gal"),
        cat("temperature", t("Temperature"), vec![
            u("c", t("Celsius"), "°C", Conv::Same),
            u("f", t("Fahrenheit"), "°F", Conv::Fahrenheit),
            u("k", t("Kelvin"), "K", Conv::Kelvin),
        ], "c", "f"),
        cat("area", t("Area"), vec![
            fu("cm2", t("Square centimetre"), "cm²", "0.0001"),
            fu("m2", t("Square metre"), "m²", "1"),
            fu("a", t("Are"), "a", "100"),
            fu("ha", t("Hectare"), "ha", "10000"),
            fu("km2", t("Square kilometre"), "km²", "1000000"),
            fu("in2", t("Square inch"), "in²", "0.00064516"),
            fu("ft2", t("Square foot"), "ft²", "0.09290304"),
            fu("yd2", t("Square yard"), "yd²", "0.83612736"),
            fu("ac", t("Acre"), "ac", "4046.8564224"),
            fu("mi2", t("Square mile"), "mi²", "2589988.110336"),
        ], "m2", "ft2"),
        cat("speed", t("Speed"), vec![
            fu("ms", t("Metre per second"), "m/s", "1"),
            u("kmh", t("Kilometre per hour"), "km/h", Conv::KmH),
            fu("mph", t("Mile per hour"), "mph", "0.44704"),
            u("kn", t("Knot"), "kn", Conv::Knot),
            fu("fts", t("Foot per second"), "ft/s", "0.3048"),
        ], "kmh", "mph"),
        cat("data", t("Data"), vec![
            fu("bit", t("Bit"), "bit", "0.125"),
            fu("B", t("Byte"), "B", "1"),
            fu("kB", t("Kilobyte"), "kB", "1000"),
            fu("MB", t("Megabyte"), "MB", "1000000"),
            fu("GB", t("Gigabyte"), "GB", "1000000000"),
            fu("TB", t("Terabyte"), "TB", "1000000000000"),
            fu("KiB", t("Kibibyte"), "KiB", "1024"),
            fu("MiB", t("Mebibyte"), "MiB", "1048576"),
            fu("GiB", t("Gibibyte"), "GiB", "1073741824"),
            fu("TiB", t("Tebibyte"), "TiB", "1099511627776"),
        ], "GB", "GiB"),
        cat("time", t("Time"), vec![
            fu("ms", t("Millisecond"), "ms", "0.001"),
            fu("s", t("Second"), "s", "1"),
            fu("min", t("Minute"), "min", "60"),
            fu("h", t("Hour"), "h", "3600"),
            fu("d", t("Day"), "d", "86400"),
            fu("wk", t("Week"), "wk", "604800"),
            fu("mo", t("Month (average)"), "mo", "2629746"),
            fu("yr", t("Year (average)"), "yr", "31556952"),
        ], "h", "min"),
        cat("pressure", t("Pressure"), vec![
            fu("pa", t("Pascal"), "Pa", "1"),
            fu("kpa", t("Kilopascal"), "kPa", "1000"),
            fu("bar", t("Bar"), "bar", "100000"),
            fu("psi", t("Pound per square inch"), "psi", "6894.757293168361"),
            fu("atm", t("Atmosphere"), "atm", "101325"),
            fu("mmhg", t("Millimetre of mercury"), "mmHg", "133.322387415"),
        ], "bar", "psi"),
        cat("energy", t("Energy"), vec![
            fu("j", t("Joule"), "J", "1"),
            fu("kj", t("Kilojoule"), "kJ", "1000"),
            fu("cal", t("Calorie"), "cal", "4.184"),
            fu("kcal", t("Kilocalorie"), "kcal", "4184"),
            fu("wh", t("Watt-hour"), "Wh", "3600"),
            fu("kwh", t("Kilowatt-hour"), "kWh", "3600000"),
            fu("btu", t("British thermal unit"), "BTU", "1055.05585262"),
        ], "kcal", "kj"),
        cat("power", t("Power"), vec![
            fu("w", t("Watt"), "W", "1"),
            fu("kw", t("Kilowatt"), "kW", "1000"),
            fu("ps", t("Horsepower (metric, PS)"), "PS", "735.49875"),
            fu("hp", t("Horsepower (mechanical)"), "hp", "745.69987158227022"),
        ], "kw", "ps"),
        cat("fuel", t("Fuel use"), vec![
            fu("l100", t("Litres per 100 km"), "L/100 km", "1"),
            u("kml", t("Kilometres per litre"), "km/L", Conv::Inverse(d("100"))),
            u("mpg", t("Miles per gallon (US)"), "mpg", Conv::Inverse(d("235.2145833"))),
            u("mpguk", t("Miles per gallon (UK)"), "mpg (UK)", Conv::Inverse(d("282.4809363"))),
        ], "l100", "kml"),
        cat("angle", t("Angle"), vec![
            fu("deg", t("Degree"), "°", "1"),
            fu("rad", t("Radian"), "rad", "57.29577951308232087679815481410517"),
            fu("grad", t("Gradian"), "gon", "0.9"),
            fu("turn", t("Turn"), "tr", "360"),
        ], "deg", "rad"),
        cat("torque", t("Torque"), vec![
            fu("nm", t("Newton metre"), "N·m", "1"),
            fu("kgfm", t("Kilogram-force metre"), "kgf·m", "9.80665"),
            fu("lbft", t("Pound-foot"), "lbf·ft", "1.3558179483314004"),
            fu("lbin", t("Pound-inch"), "lbf·in", "0.1129848290276167"),
        ], "nm", "lbft"),
        // Counted in revolutions per minute, so that rpm and hertz convert exactly.
        cat("frequency", t("Frequency"), vec![
            fu("hz", t("Hertz"), "Hz", "60"),
            fu("khz", t("Kilohertz"), "kHz", "60000"),
            fu("mhz", t("Megahertz"), "MHz", "60000000"),
            fu("ghz", t("Gigahertz"), "GHz", "60000000000"),
            fu("rpm", t("Revolutions per minute"), "rpm", "1"),
            fu("rads", t("Radian per second"), "rad/s", "9.549296585513720146133025802350861"),
        ], "rpm", "hz"),
    ]
}

/// Every category, in the order the Android app shows them.
pub fn all() -> &'static [Category] {
    static ALL: OnceLock<Vec<Category>> = OnceLock::new();
    ALL.get_or_init(build)
}

pub fn category(id: &str) -> &'static Category {
    all().iter().find(|c| c.id == id).unwrap_or(&all()[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(c: &str, v: &str, from: &str, to: &str) -> Option<String> {
        let cat = category(c);
        cat.convert(&d(v), cat.unit(from).unwrap(), cat.unit(to).unwrap()).map(|x| crate::data::engine::rounded(&x).to_plain_string())
    }

    #[test]
    fn converts() {
        assert_eq!(conv("length", "1", "in", "cm").as_deref(), Some("2.54"));
        assert_eq!(conv("temperature", "100", "c", "f").as_deref(), Some("212"));
        assert_eq!(conv("temperature", "-40", "f", "c").as_deref(), Some("-40"));
        assert_eq!(conv("temperature", "0", "k", "c").as_deref(), Some("-273.15"));
        assert_eq!(conv("speed", "100", "kmh", "ms").as_deref(), Some("27.7777777778"));
        assert_eq!(conv("fuel", "5", "l100", "kml").as_deref(), Some("20"));
        assert_eq!(conv("fuel", "0", "kml", "l100"), None);
        assert_eq!(conv("data", "1", "GiB", "MB").as_deref(), Some("1073.741824"));
        assert_eq!(all().len(), 15);
    }

    #[test]
    fn torque_and_frequency() {
        assert_eq!(conv("torque", "100", "nm", "lbft").as_deref(), Some("73.7562149277"));
        assert_eq!(conv("torque", "10", "kgfm", "nm").as_deref(), Some("98.0665"));
        assert_eq!(conv("torque", "12", "lbin", "lbft").as_deref(), Some("1"));
        assert_eq!(conv("frequency", "6000", "rpm", "hz").as_deref(), Some("100"));
        assert_eq!(conv("frequency", "50", "hz", "rpm").as_deref(), Some("3000"));
        assert_eq!(conv("frequency", "2.4", "ghz", "mhz").as_deref(), Some("2400"));
        assert_eq!(conv("frequency", "1", "hz", "rads").as_deref(), Some("6.28318530718"));
        assert_eq!((category("torque").default_from, category("frequency").default_to), ("nm", "hz"));
    }
}
