//! Row types shared by every screener stage.
//!
//! The Python version passed `pandas.DataFrame` objects around. The schema is
//! fixed, so here every stage works on typed rows instead: [`StockRow`] carries
//! the full persisted schema and [`TechnicalRow`] carries the technical stage
//! output before it is merged back into [`StockRow`].

use rusqlite::Row;
use rusqlite::ToSql;
use rusqlite::types::{ToSqlOutput, Value};

/// A single value as it is written to, or read from, SQLite.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null,
    Text(String),
    Real(f64),
    Integer(i64),
}

impl SqlValue {
    pub fn text(value: Option<&str>) -> Self {
        match value {
            Some(value) => SqlValue::Text(value.to_string()),
            None => SqlValue::Null,
        }
    }

    pub fn real(value: Option<f64>) -> Self {
        match value {
            Some(value) if value.is_finite() => SqlValue::Real(value),
            _ => SqlValue::Null,
        }
    }

    pub fn boolean(value: Option<bool>) -> Self {
        match value {
            Some(value) => SqlValue::Integer(i64::from(value)),
            None => SqlValue::Null,
        }
    }
}

impl ToSql for SqlValue {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            SqlValue::Null => ToSqlOutput::Owned(Value::Null),
            SqlValue::Text(value) => ToSqlOutput::Borrowed(value.as_str().into()),
            SqlValue::Real(value) => ToSqlOutput::Owned(Value::Real(*value)),
            SqlValue::Integer(value) => ToSqlOutput::Owned(Value::Integer(*value)),
        })
    }
}

// Field kinds, so one declaration drives the struct, the SQL schema, the write
// path and the read path.

macro_rules! field_type {
    (text) => { Option<String> };
    (real) => { Option<f64> };
    (flag) => { Option<bool> };
}

macro_rules! field_sql_type {
    (text) => {
        "TEXT"
    };
    (real) => {
        "REAL"
    };
    (flag) => {
        "INTEGER"
    };
}

macro_rules! field_to_sql {
    (text, $row:ident, $field:ident) => {
        SqlValue::text($row.$field.as_deref())
    };
    (real, $row:ident, $field:ident) => {
        SqlValue::real($row.$field)
    };
    // A row that never went through the potential-stock filter is stored as
    // `false`, so the `= 1` screener filter stays simple.
    (flag, $row:ident, $field:ident) => {
        SqlValue::boolean(Some($row.$field.unwrap_or(false)))
    };
}

macro_rules! field_from_sql {
    (flag, $row:ident, $column:literal) => {
        $row.get::<_, Option<i64>>($column)?.map(|value| value != 0)
    };
    ($kind:ident, $row:ident, $column:literal) => {
        $row.get($column)?
    };
}

/// Declare the persisted schema once: `kind field => "SQL column"`, in the
/// order the columns live in SQLite.
macro_rules! stock_row {
    ($($kind:tt $field:ident => $column:literal),* $(,)?) => {
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct StockRow {
            $(pub $field: field_type!($kind),)*
        }

        impl StockRow {
            /// Column name and SQLite type, in persisted order.
            pub const COLUMNS: &'static [(&'static str, &'static str)] =
                &[$(($column, field_sql_type!($kind)),)*];

            /// Values in [`Self::COLUMNS`] order.
            pub fn sql_values(&self) -> Vec<SqlValue> {
                vec![$(field_to_sql!($kind, self, $field),)*]
            }

            /// Read a row by column name, so any column order works.
            pub fn from_sql_row(row: &Row<'_>) -> rusqlite::Result<Self> {
                Ok(StockRow {
                    $($field: field_from_sql!($kind, row, $column),)*
                })
            }
        }
    };
}

stock_row! {
    text ticker => "Ticker",
    text company => "Company",
    text sector => "Sector",
    real market_cap => "Market Cap",
    real market_cap_score => "Market Cap Score",
    real forward_pe => "Forward P/E",
    real forward_pe_score => "Forward P/E Score",
    real peg => "PEG",
    real peg_score => "PEG Score",
    real ps => "P/S",
    real ps_score => "P/S Score",
    real pfcf => "P/FCF",
    real pfcf_score => "P/FCF Score",
    real eps_past_5y => "EPS Past 5Y",
    real eps_past_5y_score => "EPS Past 5Y Score",
    real sales_past_5y => "Sales Past 5Y",
    real sales_past_5y_score => "Sales Past 5Y Score",
    real eps_quarter_over_quarter => "EPS Quarter Over Quarter",
    real sales_quarter_over_quarter => "Sales Quarter Over Quarter",
    real roe => "ROE",
    real roe_score => "ROE Score",
    real roic => "ROIC",
    real roic_score => "ROIC Score",
    real profit_margin => "Profit Margin",
    real profit_margin_score => "Profit Margin Score",
    real gross_margin => "Gross Margin",
    real gross_margin_score => "Gross Margin Score",
    real operating_margin => "Operating Margin",
    real debt_equity => "Debt/Equity",
    real debt_equity_score => "Debt/Equity Score",
    real short_interest => "Short Interest",
    real sma200 => "200-Day Simple Moving Average",
    real high_52w => "52W High",
    real target_price => "Target Price",
    real target_price_upside => "Target Price Upside",
    flag potential_stock => "Potential Stock",
    real price => "Price",
    real change => "Change",
    real volume => "Volume",
    real quote_price => "Quote Price",
    real quote_change => "Quote Change",
    real quote_change_percent => "Quote Change Percent",
    real quote_volume => "Quote Volume",
    real fundamental_score => "Fundamental Score",
    real long_term_score => "Long Term Score",
    real mid_term_score => "Mid Term Score",
    real short_term_score => "Short Term Score",
    real technical_score => "Technical Score",
    real ema200_distance => "EMA200Distance",
    real roc125 => "ROC125",
    real ema50_distance => "EMA50Distance",
    real roc20 => "ROC20",
    real ppo_slope3 => "PPO Slope3",
    real rsi14 => "RSI14",
    real total_score => "Total Score",
}

impl StockRow {
    pub fn with_ticker(ticker: &str) -> Self {
        StockRow {
            ticker: Some(ticker.to_string()),
            ..StockRow::default()
        }
    }

    pub fn ticker_str(&self) -> &str {
        self.ticker.as_deref().unwrap_or("")
    }

    /// Copy the technical stage output for this ticker onto the row. Mirrors the
    /// Python `fundamental_data.merge(technical_data, on="Ticker", how="left")`.
    pub fn merge_technical(&mut self, technical: &TechnicalRow) {
        self.quote_price = technical.quote_price;
        self.quote_change = technical.quote_change;
        self.quote_change_percent = technical.quote_change_percent;
        self.quote_volume = technical.quote_volume;
        self.long_term_score = technical.long_term_score;
        self.mid_term_score = technical.mid_term_score;
        self.short_term_score = technical.short_term_score;
        self.technical_score = technical.technical_score;
        self.ema200_distance = technical.ema200_distance;
        self.roc125 = technical.roc125;
        self.ema50_distance = technical.ema50_distance;
        self.roc20 = technical.roc20;
        self.ppo_slope3 = technical.ppo_slope3;
        self.rsi14 = technical.rsi14;
    }
}

/// Technical stage row, matching the Python `DEFAULT_COLUMNS` of
/// `technical_score_calculator`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TechnicalRow {
    pub ticker: String,
    pub quote_price: Option<f64>,
    pub quote_change: Option<f64>,
    pub quote_change_percent: Option<f64>,
    pub quote_volume: Option<f64>,
    pub long_term_score: Option<f64>,
    pub mid_term_score: Option<f64>,
    pub short_term_score: Option<f64>,
    pub technical_score: Option<f64>,
    pub ema200_distance: Option<f64>,
    pub roc125: Option<f64>,
    pub ema50_distance: Option<f64>,
    pub roc20: Option<f64>,
    pub ppo_slope3: Option<f64>,
    pub rsi14: Option<f64>,
}
