//! `fikra usage`: balance and recent usage for the signed-in Fikra API key.

use codex_http_client::ClientRouteClass;
use codex_http_client::HttpClientFactory;
use codex_http_client::OutboundProxyPolicy;
use serde_json::Value;

const FIKRA_API: &str = "https://fikraapi.co.ke/v1";

/// Display-only conversion, matching the KES price used on the pricing page.
const KES_PER_USD: f64 = 130.0;

async fn get_json(
    client: &codex_http_client::HttpClient,
    url: &str,
    api_key: &str,
) -> Result<Value, String> {
    let response = client
        .get(url)
        .bearer_auth(api_key)
        .send()
        .await
        .map_err(|err| format!("could not reach the Fikra API: {err}"))?;
    let status = response.status().as_u16();
    if status == 401 || status == 403 {
        return Err("the Fikra API rejected this key. Run `fikra login` again.".to_string());
    }
    if status >= 400 {
        return Err(format!("the Fikra API returned HTTP {status}"));
    }
    response
        .json::<Value>()
        .await
        .map_err(|err| format!("unexpected response from the Fikra API: {err}"))
}

fn human_tokens(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.2}B", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1}M", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.1}K", n / 1e3)
    } else {
        format!("{n:.0}")
    }
}

/// Fetch balance and the last `days` days of usage and render them as text.
pub async fn fikra_usage_report(api_key: &str, days: u32) -> Result<String, String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err("no API key. Run `fikra login` or set FIKRA_API_KEY.".to_string());
    }
    let days = days.clamp(1, 90);
    let factory = HttpClientFactory::new(OutboundProxyPolicy::ReqwestDefault);
    let client = factory
        .build_client(FIKRA_API, ClientRouteClass::Other)
        .map_err(|err| format!("could not build HTTP client: {err}"))?;

    let balance = get_json(&client, &format!("{FIKRA_API}/balance"), api_key).await?;
    let usage = get_json(&client, &format!("{FIKRA_API}/usage?days={days}"), api_key).await?;

    let mut out = String::new();
    let total = balance.get("total").and_then(Value::as_f64).unwrap_or(0.0);
    // A plan is an allowance, not credit, so the wallet is expected to read
    // zero for a subscriber. Show the allowance before the wallet so a paying
    // customer is never told to top up.
    let plan = balance.get("plan").filter(|value| !value.is_null());
    let currency = balance
        .get("currency")
        .and_then(Value::as_str)
        .unwrap_or("USD")
        .to_ascii_uppercase();
    if let Some(plan) = plan {
        render_plan(&mut out, plan, &currency);
    }
    // Fikra Code is priced in KES for Kenyan accounts, so lead with that balance
    // instead of always reporting dollars.
    if currency == "KES" {
        let kes = balance
            .get("total_local")
            .or_else(|| balance.get("total_kes"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        out.push_str(&format!("Balance       KES {kes:.2} (${total:.2})\n"));
    } else {
        out.push_str(&format!("Balance       ${total:.2}\n"));
    }
    if let Some(tier) = balance.get("tier").and_then(Value::as_str) {
        out.push_str(&format!("Account tier  {tier}\n"));
    }
    out.push_str(&format!("\nLast {days} days\n"));
    out.push_str("  date         requests      tokens       cost\n");
    let mut sum_req = 0.0;
    let mut sum_tok = 0.0;
    let mut sum_cost = 0.0;
    if let Some(daily) = usage.get("daily").and_then(Value::as_array) {
        for day in daily {
            let req = day.get("requests").and_then(Value::as_f64).unwrap_or(0.0);
            let tok = day
                .get("prompt_tokens")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                + day
                    .get("completion_tokens")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
            let cost = day.get("cost_usd").and_then(Value::as_f64).unwrap_or(0.0);
            sum_req += req;
            sum_tok += tok;
            sum_cost += cost;
            let date = day.get("date").and_then(Value::as_str).unwrap_or("?");
            out.push_str(&format!(
                "  {date}  {req:>8.0}  {:>10}  ${cost:>8.4}\n",
                human_tokens(tok)
            ));
        }
    }
    out.push_str(&format!(
        "  total       {sum_req:>8.0}  {:>10}  ${sum_cost:>8.4}\n",
        human_tokens(sum_tok)
    ));
    if total <= 0.0 && plan.is_none() {
        out.push_str(
            "\nYour balance is $0. Top up from $5 or get Fikra Code for KES 200 a week: https://fikraapi.co.ke/code/pricing\n",
        );
    }
    Ok(out)
}

/// Renders the 5-hour and weekly allowance of an active plan.
///
/// Both windows report allowance, spend and what is left, so the answer to
/// "how much can I still use" does not depend on knowing the plan rules.
fn render_plan(out: &mut String, plan: &Value, currency: &str) {
    let name = plan
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| plan.get("plan").and_then(Value::as_str))
        .unwrap_or("plan");
    let status = plan.get("status").and_then(Value::as_str).unwrap_or("active");
    let seats = plan.get("seats").and_then(Value::as_u64).unwrap_or(1);
    if seats > 1 {
        out.push_str(&format!("Plan          {name} ({status}, {seats} seats)\n"));
    } else {
        out.push_str(&format!("Plan          {name} ({status})\n"));
    }
    for (label, key) in [("5-hour", "five_hour"), ("Weekly", "week")] {
        let Some(window) = plan.get(key) else {
            continue;
        };
        let left = window
            .get("remaining_usd")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let allowance = window
            .get("allowance_usd")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if currency == "KES" {
            out.push_str(&format!(
                "{label:<14}KES {:.2} left of KES {:.2}\n",
                left * KES_PER_USD,
                allowance * KES_PER_USD
            ));
        } else {
            out.push_str(&format!("{label:<14}${left:.2} left of ${allowance:.2}\n"));
        }
    }
    if let Some(end) = plan
        .get("current_period_end")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
    {
        let end = end.split('T').next().unwrap_or(end);
        out.push_str(&format!("Renews        {end}\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::human_tokens;

    fn plan_json() -> serde_json::Value {
        serde_json::json!({
            "id": "sub_1",
            "plan": "pro",
            "name": "Pro",
            "status": "active",
            "seats": 1,
            "current_period_end": "2026-12-28T09:00:00+00:00",
            "five_hour": {
                "allowance_usd": 1.5, "spent_usd": 0.5, "remaining_usd": 1.0
            },
            "week": {
                "allowance_usd": 8.0, "spent_usd": 2.0, "remaining_usd": 6.0
            }
        })
    }

    #[test]
    fn renders_a_plan_with_both_windows() {
        let mut out = String::new();
        super::render_plan(&mut out, &plan_json(), "USD");
        assert!(out.contains("Pro (active)"), "{out}");
        assert!(out.contains("5-hour"), "{out}");
        assert!(out.contains("$1.00 left of $1.50"), "{out}");
        assert!(out.contains("Weekly"), "{out}");
        assert!(out.contains("$6.00 left of $8.00"), "{out}");
        assert!(out.contains("Renews        2026-12-28"), "{out}");
    }

    #[test]
    fn renders_kes_when_the_account_is_priced_in_kes() {
        let mut out = String::new();
        super::render_plan(&mut out, &plan_json(), "KES");
        assert!(out.contains("KES 130.00 left"), "{out}");
        assert!(out.contains("KES 195.00"), "{out}");
    }

    #[test]
    fn a_multi_seat_plan_says_so() {
        let mut plan = plan_json();
        plan["seats"] = serde_json::json!(3);
        let mut out = String::new();
        super::render_plan(&mut out, &plan, "USD");
        assert!(out.contains("3 seats"), "{out}");
    }

    #[test]
    fn a_plan_without_a_period_end_omits_the_renewal_line() {
        let mut plan = plan_json();
        plan["current_period_end"] = serde_json::json!(null);
        let mut out = String::new();
        super::render_plan(&mut out, &plan, "USD");
        assert!(!out.contains("Renews"), "{out}");
    }

    #[test]
    fn formats_token_counts() {
        assert_eq!(human_tokens(950.0), "950");
        assert_eq!(human_tokens(22_323_497.0), "22.3M");
        assert_eq!(human_tokens(3_824_827_726.0), "3.82B");
    }
}
