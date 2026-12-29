//! The receipt as plain text for the printer. The app normally sends the drawn receipt; this is what prints without one.
use crate::escpos::{Escpos, Side, wrap};
use serde::Deserialize;

/// A bill as the web app has it (web/src/types/order.ts); fields a receipt does not use are ignored.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub daily_token: serde_json::Value,
    #[serde(rename = "type")]
    pub kind: String,
    pub items: Vec<Item>,
    #[serde(default)]
    pub subtotal: f64,
    #[serde(default)]
    pub discount: f64,
    #[serde(default)]
    pub tax_rate: f64,
    #[serde(default)]
    pub tax: f64,
    #[serde(default)]
    pub delivery_fee: f64,
    #[serde(default)]
    pub total: f64,
    #[serde(default)]
    pub returned_total: f64,
    pub payment_method: Option<String>,
    #[serde(default)]
    pub payment_status: String,
    /// Set when part was paid now and the rest went on khata.
    #[serde(default)]
    pub payments: Vec<Payment>,
    #[serde(default)]
    pub status: String,
    pub area: Option<String>,
    pub address: Option<String>,
    pub rider: Option<String>,
    pub taken_by: Option<String>,
    pub customer: Option<Customer>,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    /// Goods sold by length or weight have parts: 2.5 ft.
    pub qty: f64,
    #[serde(default)]
    pub price: f64,
    pub unit: Option<String>,
    pub size_name: Option<String>,
    pub note: Option<String>,
}

#[derive(Deserialize)]
pub struct Payment {
    pub method: String,
    pub amount: f64,
}

#[derive(Deserialize)]
pub struct Customer {
    pub name: String,
    pub phone: Option<String>,
}

/// What the receipt header and footer carry; the web app sends it with the bill.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    /// The store's name.
    #[serde(default)]
    pub restaurant: String,
    /// The shop and its address on one line.
    pub branch: Option<String>,
    pub phone: Option<String>,
    pub ntn: Option<String>,
    pub strn: Option<String>,
    pub footer: Option<String>,
    /// The logo's image file, loaded before printing, never sent.
    #[serde(skip)]
    pub logo_file: Option<Vec<u8>>,
}

/// 12345.6 -> "12,346"
fn number(amount: f64) -> String {
    let whole = amount.round() as i64;
    let digits = whole.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if whole < 0 { format!("-{out}") } else { out }
}

fn rs(amount: f64) -> String {
    format!("Rs {}", number(amount))
}

pub fn token(order: &Order) -> String {
    match &order.daily_token {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Without needless zeros: 2.5, 10, 62.5.
fn plain(value: f64) -> String {
    format!("{}", (value * 1000.0).round() / 1000.0)
}

/// "2.5 ft"; single pieces go without a unit.
fn quantity(item: &Item) -> String {
    match item.unit.as_deref() {
        None | Some("") | Some("pc") => plain(item.qty),
        Some(unit) => format!("{} {unit}", plain(item.qty)),
    }
}

/// A line is charged in whole rupees, as everywhere in the app (web/shared/quantity.ts).
fn line_total(item: &Item) -> f64 {
    ((item.price * item.qty * 1e4).round() / 1e4).round()
}

fn method_name(method: &str) -> &str {
    match method {
        "cash" => "Cash",
        "card" => "Card",
        "jazzcash" => "JazzCash",
        "easypaisa" => "Easypaisa",
        "bank" => "Bank transfer",
        "khata" => "Khata balance",
        other => other,
    }
}

fn details_block(p: &mut Escpos, order: &Order) {
    let date = chrono::DateTime::parse_from_rfc3339(&order.created_at)
        .ok()
        .map(|date| date.with_timezone(&chrono::FixedOffset::east_opt(5 * 3600).expect("PKT offset")).format("%d %b %Y, %I:%M %p").to_string())
        .unwrap_or_else(|| "Unavailable".to_string());
    let mut lines = vec![format!("Date  {date}")];
    if let Some(customer) = &order.customer {
        lines.push(format!("Customer  {}", customer.name));
        if let Some(phone) = &customer.phone {
            lines.push(format!("Phone  {phone}"));
        }
    }
    if order.kind == "delivery" {
        let address: Vec<&str> = [order.area.as_deref(), order.address.as_deref()].into_iter().flatten().collect();
        if !address.is_empty() {
            lines.push(format!("Address  {}", address.join(", ")));
        }
    }
    if let Some(rider) = &order.rider {
        lines.push(format!("Rider  {rider}"));
    }
    let width = p.width;
    for text in lines.iter().flat_map(|line| wrap(line, width)) {
        p.line(&text);
    }
}

/// The customer's receipt. Optional lines are left off while empty.
pub fn receipt(order: &Order, header: &Header, width: usize) -> Vec<u8> {
    receipt_impl(order, header, width, false)
}

/// The driver renderer consumes a private stamp marker. Never send that marker to a RAW printer.
pub fn receipt_for_driver(order: &Order, header: &Header, width: usize) -> Vec<u8> {
    receipt_impl(order, header, width, true)
}

fn paid_stamp(order: &Order) -> Option<u8> {
    if order.payment_status != "paid" || order.status == "cancelled" {
        return None;
    }
    Some(match order.payment_method.as_deref() {
        Some("cash") => 1,
        Some("card") => 2,
        Some("jazzcash") => 3,
        Some("easypaisa") => 4,
        Some("bank") => 5,
        _ => 0,
    })
}

pub(crate) fn stamp_method(code: u8) -> Option<&'static str> {
    match code {
        0 => Some(""),
        1 => Some("CASH"),
        2 => Some("CARD"),
        3 => Some("JAZZCASH"),
        4 => Some("EASYPAISA"),
        5 => Some("BANK"),
        _ => None,
    }
}

fn receipt_impl(order: &Order, header: &Header, width: usize, driver: bool) -> Vec<u8> {
    let mut p = Escpos::new(width);
    p.align(Side::Center);
    if let Some(image) = header.logo_file.as_deref().and_then(|file| crate::logo::raster(file, width)) {
        p.bytes.extend(image);
        p.line("");
    }
    p.bold(true);
    p.size(2);
    for text in wrap(&header.restaurant, width / 2) {
        p.line(&text);
    }
    p.size(1);
    p.bold(false);
    let ntn = header.ntn.as_ref().map(|n| format!("NTN {n}"));
    let strn = header.strn.as_ref().map(|n| format!("STRN {n}"));
    for text in [&header.branch, &header.phone, &ntn, &strn].into_iter().flatten().flat_map(|t| wrap(t, width)) {
        p.line(&text);
    }
    p.rule('-');
    p.align(Side::Left);
    p.bold(true);
    p.line(&format!("Bill #{}", token(order)));
    p.bold(false);
    details_block(&mut p, order);
    p.rule('-');
    p.bold(true);
    p.pair("ITEM", "AMOUNT");
    p.bold(false);
    for item in &order.items {
        let value = number(line_total(item));
        let room = width.saturating_sub(value.len() + 1).max(1);
        for (i, text) in wrap(&item.name, room).iter().enumerate() {
            if i == 0 { p.pair(text, &value); } else { p.line(text); }
        }
        let size = item.size_name.as_deref().filter(|s| !s.is_empty());
        let mut below: Vec<String> = size.map(str::to_string).into_iter().collect();
        below.push(format!("{} x {}", quantity(item), plain(item.price)));
        below.extend(item.note.as_deref().filter(|n| !n.is_empty()).map(|n| format!("\"{n}\"")));
        for text in below.iter().flat_map(|t| wrap(t, width.saturating_sub(3))) {
            p.line(&format!("   {text}"));
        }
    }
    p.rule('-');
    let stamp = paid_stamp(order);
    if driver && let Some(code) = stamp {
        // An internal command, parsed only by driver_print. It consumes zero lines.
        p.bytes.extend([0x1d, b'~', code]);
    }
    p.pair("Subtotal", &rs(order.subtotal));
    if order.discount > 0.0 {
        p.pair("Discount", &format!("- {}", rs(order.discount)));
    }
    if order.tax > 0.0 {
        p.pair(&format!("Tax ({}%)", order.tax_rate), &rs(order.tax));
    }
    if order.delivery_fee > 0.0 {
        p.pair("Delivery", &rs(order.delivery_fee));
    }
    p.bold(true);
    let total = rs(order.total);
    if total.len() + 6 <= width / 2 { p.size(2); }
    p.pair("Total", &total);
    p.size(1);
    p.bold(false);
    for payment in &order.payments {
        p.pair(method_name(&payment.method), &rs(payment.amount));
    }
    if order.returned_total > 0.0 {
        p.pair("Returned", &format!("- {}", rs(order.returned_total)));
    }
    p.align(Side::Center);
    p.bold(true);
    if order.status == "cancelled" {
        p.line("*** CANCELLED ***");
    } else if order.payment_status == "khata" {
        p.line(if order.payments.is_empty() { "ON ACCOUNT (KHATA)" } else { "PART PAID" });
    } else if !driver && let Some(code) = stamp {
        let method = stamp_method(code).unwrap_or("");
        p.invert(true);
        p.line(&if method.is_empty() { "  PAID  ".to_string() } else { format!("  PAID / {method}  ") });
        p.invert(false);
    }
    p.bold(false);
    p.rule('-');
    for text in wrap(header.footer.as_deref().unwrap_or("Thank you! Please come again."), width) {
        p.line(&text);
    }
    if let Some(name) = &order.taken_by {
        for line in wrap(&format!("Sold by {name}"), width) { p.line(&line); }
    }
    p.cut();
    p.bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bill(changes: serde_json::Value) -> Order {
        let mut order = serde_json::json!({
            "dailyToken": 12, "type": "takeaway", "createdAt": "2026-12-27T17:19:09Z", "status": "completed",
            "subtotal": 5866, "discount": 66, "taxRate": 0, "tax": 0, "total": 5800, "paymentStatus": "paid", "paymentMethod": "cash",
            "items": [
                { "name": "Basin mixer", "qty": 2, "price": 2850, "unit": "pc", "sizeName": "Chrome" },
                { "name": "Electric wire", "qty": 2.5, "price": 62.5, "unit": "ft" },
                { "name": "Elbow", "qty": 1, "price": 10 }
            ]
        });
        for (key, value) in changes.as_object().unwrap() {
            order[key] = value.clone();
        }
        serde_json::from_value(order).unwrap()
    }

    /// The printable text of a slip: ESC/POS commands removed.
    fn text(bytes: &[u8]) -> String {
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                0x1b if bytes.get(i + 1) == Some(&b'@') => i += 2,
                0x1b => i += 3,
                0x1d if bytes.get(i + 1) == Some(&b'V') => i += 4,
                0x1d => i += 3,
                b => {
                    out.push(b);
                    i += 1;
                }
            }
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn measured_goods_keep_their_parts_and_unit_and_whole_rupee_amounts() {
        let slip = text(&receipt(&bill(serde_json::json!({})), &Header::default(), 48));
        assert!(slip.contains("Bill #12") && slip.contains("Chrome") && slip.contains("2 x 2850") && slip.contains("5,700"));
        assert!(slip.contains("2.5 ft x 62.5") && slip.contains("156"), "{slip}");
        assert!(slip.contains("- Rs 66") && slip.contains("Rs 5,800") && !slip.contains("Tax"));
    }

    #[test]
    fn receipt_fits_both_rolls_and_names_the_store() {
        let header = Header { restaurant: "Al Madina Sanitary and Paints".into(), ntn: Some("123".into()), ..Header::default() };
        for width in [32, 48] {
            let bytes = receipt(&bill(serde_json::json!({ "tax": 100, "taxRate": 5 })), &header, width);
            let slip = text(&bytes);
            assert!(slip.contains("Al Madina") && slip.contains("NTN 123") && slip.contains("Tax (5%)") && slip.contains("PAID / CASH"));
            assert!(slip.lines().all(|line| line.len() <= width), "{slip}");
            assert!(bytes.ends_with(&[0x1d, b'V', 66, 0]));
        }
    }

    #[test]
    fn khata_and_returns_are_told_and_never_stamped_paid() {
        let part = bill(serde_json::json!({ "paymentStatus": "khata", "returnedTotal": 200, "payments": [{ "method": "cash", "amount": 5000 }, { "method": "khata", "amount": 800 }] }));
        let slip = text(&receipt(&part, &Header::default(), 48));
        assert!(slip.contains("PART PAID") && slip.contains("Khata balance") && slip.contains("Rs 800") && slip.contains("- Rs 200"));
        let whole = text(&receipt(&bill(serde_json::json!({ "paymentStatus": "khata" })), &Header::default(), 48));
        assert!(whole.contains("ON ACCOUNT (KHATA)") && !whole.contains("PAID /"));
        let cancelled = text(&receipt(&bill(serde_json::json!({ "status": "cancelled" })), &Header::default(), 48));
        assert!(cancelled.contains("CANCELLED") && !cancelled.contains("PAID /"));
    }

    #[test]
    fn the_stamp_marker_is_for_the_driver_only() {
        let marker = |bytes: &[u8]| bytes.windows(2).any(|w| w == [0x1d, b'~']);
        let paid = bill(serde_json::json!({}));
        assert!(!marker(&receipt(&paid, &Header::default(), 48)));
        assert!(marker(&receipt_for_driver(&paid, &Header::default(), 48)));
        assert!(!marker(&receipt_for_driver(&bill(serde_json::json!({ "status": "cancelled" })), &Header::default(), 48)));
    }

    #[test]
    fn the_logo_is_above_the_name() {
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(40, 40, image::Rgba([0, 0, 0, 255])).write_to(&mut file, image::ImageFormat::Png).unwrap();
        let header = Header { restaurant: "Al Madina".into(), logo_file: Some(file.into_inner()), ..Header::default() };
        let bytes = receipt(&bill(serde_json::json!({})), &header, 48);
        let logo = bytes.windows(4).position(|w| w == [0x1d, b'v', b'0', 0]).expect("a raster image");
        assert!(logo < bytes.windows(9).position(|w| w == b"Al Madina").unwrap());
    }
}
