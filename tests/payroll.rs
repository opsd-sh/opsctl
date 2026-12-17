mod support;

use serde_json::{Value, json};
use support::{
    fixtures::{B, DATE, I, P, U, employment, password_file, run, scheme},
    http::{check, request, requests, requests_with_base_url},
};

fn calculation() -> Value {
    let amounts = json!({"gross_pay_pence":300000,"income_tax_pence":0,"employee_ni_pence":0,"employer_ni_pence":0,"net_pay_pence":300000});
    let zero = json!({"gross_pay_pence":0,"income_tax_pence":0,"employee_ni_pence":0,"employer_ni_pence":0,"net_pay_pence":0});
    let mut payment = amounts.clone();
    payment["employment_id"] = json!(I);
    payment["ytd"] = amounts.clone();
    let bands = json!({"at_lel_pence":0,"above_lel_to_pt_pence":0,"above_pt_to_uel_pence":0});
    payment["ni_earnings"] = bands.clone();
    payment["ni_earnings_ytd"] = bands.clone();
    payment["inputs"] = json!({"tax_code":"NT","tax_basis":"non_cumulative","ni_category":"X","previous_employment_taxable_pay_pence":0,"previous_employment_tax_paid_pence":0,"previous_ytd":zero});
    payment["inputs"]["previous_ni_earnings_ytd"] = bands;
    json!({"payroll_run_id":P,"payment_date":"2026-09-30","tax_year_start":2026,"tax_month":6,"payments":[payment],"totals":amounts})
}
#[test]
fn director_methods_and_final_payment_decisions_reach_the_api() {
    let method = json!({"method":"AL","appointed_on":"2025-10-01"});
    let mut director = employment();
    director["ni_method"] = method.clone();
    let path = format!("businesses/{B}/employments");
    check(
        &[
            "employments",
            "create",
            B,
            "--employee-id",
            U,
            "--paye-scheme-id",
            P,
            "--pay-schedule-id",
            P,
            "--start-date",
            "2026-09-01",
            "--ni-category",
            "A",
            "--ni-method",
            "AL",
            "--director-appointed-on",
            "2025-10-01",
            "--monthly-gross-pay-pence",
            "300000",
            "--normal-weekly-hours-band",
            "thirty_or_more",
            "--student-loan",
            "not_applicable",
            "--postgraduate-loan",
            "not_applicable",
            "not-provided",
        ],
        "POST",
        &path,
        Some(
            json!({"employee_id":U,"paye_scheme_id":P,"pay_schedule_id":P,"start_date":"2026-09-01",
            "ni_category":"A","ni_method":method,"student_loan":"not_applicable","postgraduate_loan":"not_applicable",
            "normal_weekly_hours_band":"thirty_or_more","monthly_gross_pay_pence":300000,"starter_information":{"type":"not_provided"}}),
        ),
        Some(director.clone()),
    );
    check(
        &[
            "employments",
            "update",
            B,
            I,
            "--ni-method",
            "AL",
            "--director-appointed-on",
            "2025-10-01",
        ],
        "PATCH",
        &format!("{path}/{I}"),
        Some(json!({"ni_method":method})),
        Some(director.clone()),
    );
    director["ni_method"] = json!({"method":"ordinary"});
    check(
        &["employments", "update", B, I, "--ni-method", "ordinary"],
        "PATCH",
        &format!("{path}/{I}"),
        Some(json!({"ni_method":{"method":"ordinary"}})),
        Some(director),
    );

    let payment_path = format!("businesses/{B}/payroll-runs/{P}/employments/{I}");
    for (flag, expected) in [("false", false), ("true", true)] {
        check(
            &[
                "payroll-runs",
                "update-payment",
                B,
                P,
                I,
                "--final-director-payment",
                flag,
            ],
            "PATCH",
            &payment_path,
            Some(json!({"final_director_payment":expected})),
            None,
        );
    }
    check(
        &[
            "payroll-runs",
            "update-payment",
            B,
            P,
            I,
            "--final-director-payment",
            "true",
            "--gross-pay-pence",
            "10000",
            "--normal-weekly-hours-band",
            "other",
        ],
        "PATCH",
        &payment_path,
        Some(
            json!({"final_director_payment":true,"gross_pay_pence":10000,"normal_weekly_hours_band":"other"}),
        ),
        None,
    );
}

#[test]
fn director_filing_review_and_saved_run_show_ni_funding_and_warnings() {
    let mut saved = finalised();
    saved["payments"][0]["final_director_payment"] = json!(true);
    saved["payments"][0]["gross_pay_pence"] = json!(12500);
    let calculation = &mut saved["calculation"];
    calculation["warnings"] =
        json!([{"employee_id":U,"message":"Review separate NI calculations."}]);
    let payment = &mut calculation["payments"][0];
    payment["inputs"]["ni_method"] = json!({"method":"AL","appointed_on":"2025-10-01"});
    payment["inputs"]["annual_director_ni"] = json!(true);
    payment["inputs"]["ni_category"] = json!("A");
    payment["inputs"]["tax_code"] = json!("BR");
    payment["inputs"]["previous_ytd"] = json!({"gross_pay_pence":2510000,"income_tax_pence":502000,
        "employee_ni_pence":66950,"employer_ni_pence":370245,"net_pay_pence":1941050});
    payment["ytd"] = json!({"gross_pay_pence":2522500,"income_tax_pence":504500,
        "employee_ni_pence":101240,"employer_ni_pence":303375,"net_pay_pence":1941050});
    payment["employee_ni_pence"] = json!(34290);
    payment["employee_ni_deducted_pence"] = json!(10000);
    payment["employer_funded_employee_ni_pence"] = json!(24290);
    payment["gross_pay_pence"] = json!(12500);
    payment["income_tax_pence"] = json!(2500);
    payment["employer_ni_pence"] = json!(-66870);
    payment["net_pay_pence"] = json!(0);
    calculation["totals"] = json!({"gross_pay_pence":12500,"income_tax_pence":2500,
        "employee_ni_pence":34290,"employer_ni_pence":-66870,"net_pay_pence":0});
    let path = format!("businesses/{B}/payroll-runs/{P}");
    check(
        &["payroll-runs", "filing-review", B, P],
        "GET",
        &format!("{path}/filing-review"),
        None,
        Some(json!({"version":0,"irmark":"review-mark","people":[],"calculation":calculation})),
    );
    check(
        &["payroll-runs", "get", B, P],
        "GET",
        &path,
        None,
        Some(saved),
    );
}

fn finalised() -> Value {
    let mut v = run();
    v["status"] = json!("accepted");
    v["finalized_at"] = json!(DATE);
    v["finalized_by_user_id"] = json!(U);
    v["employment_ids"] = json!([I]);
    v["payments"] = json!([{"employment_id":I,"gross_pay_pence":300000,"normal_weekly_hours_band":"thirty_or_more"}]);
    v["calculation"] = calculation();
    v
}
#[test]
fn sole_trader_setup_preserves_the_self_assessment_utr() {
    let mut created = scheme();
    created["employer_type"] = json!("sole_trader");
    created["utr"] = json!("0123456789");
    check(
        &[
            "paye-schemes",
            "create",
            B,
            "--name",
            "PAYE",
            "--employer-type",
            "sole_trader",
            "--utr",
            "0123456789",
            "--employer-reference",
            "123/AB456",
            "--accounts-office-reference",
            "123PA00045678",
            "--tax-year-start",
            "2026",
            "--employment-allowance",
            "not_claiming",
        ],
        "POST",
        &format!("businesses/{B}/paye-schemes"),
        Some(json!({
            "name": "PAYE", "employer_type": "sole_trader", "utr": "0123456789",
            "employer_reference": "123/AB456", "accounts_office_reference": "123PA00045678",
            "tax_year_start": 2026, "employment_allowance": "not_claiming"
        })),
        Some(created),
    );
}

#[test]
fn payroll_setup_commands_send_complete_typed_requests() {
    check(
        &[
            "paye-schemes",
            "create",
            B,
            "--name",
            "PAYE",
            "--employer-reference",
            "123/AB456",
            "--employer-type",
            "company",
            "--accounts-office-reference",
            "123PA00045678",
            "--tax-year-start",
            "2026",
            "--employment-allowance",
            "not_claiming",
        ],
        "POST",
        &format!("businesses/{B}/paye-schemes"),
        Some(
            json!({"name":"PAYE","employer_type":"company","utr":null,"employer_reference":"123/AB456","accounts_office_reference":"123PA00045678","tax_year_start":2026,"employment_allowance":"not_claiming"}),
        ),
        Some(scheme()),
    );
    let schedule = json!({"id":P,"paye_scheme_id":P,"name":"Monthly staff","frequency":"monthly","created_at":DATE});
    check(
        &[
            "pay-schedules",
            "create",
            B,
            "--paye-scheme-id",
            P,
            "--name",
            "Monthly staff",
        ],
        "POST",
        &format!("businesses/{B}/pay-schedules"),
        Some(json!({"paye_scheme_id":P,"name":"Monthly staff","frequency":"monthly"})),
        Some(schedule.clone()),
    );
    check(
        &["pay-schedules", "list", B],
        "GET",
        &format!("businesses/{B}/pay-schedules"),
        None,
        Some(json!([schedule])),
    );
    check(
        &[
            "employments",
            "create",
            B,
            "--employee-id",
            U,
            "--paye-scheme-id",
            P,
            "--pay-schedule-id",
            P,
            "--start-date",
            "2026-09-01",
            "--ni-category",
            "A",
            "--monthly-gross-pay-pence",
            "300000",
            "--normal-weekly-hours-band",
            "thirty_or_more",
            "--student-loan",
            "not_applicable",
            "--postgraduate-loan",
            "not_applicable",
            "checklist",
            "--declaration",
            "A",
        ],
        "POST",
        &format!("businesses/{B}/employments"),
        Some(
            json!({"employee_id":U,"paye_scheme_id":P,"pay_schedule_id":P,"start_date":"2026-09-01","ni_category":"A","student_loan":"not_applicable","postgraduate_loan":"not_applicable","normal_weekly_hours_band":"thirty_or_more","monthly_gross_pay_pence":300000,"starter_information":{"type":"checklist","declaration":"A"}}),
        ),
        Some(employment()),
    );
    check(
        &["employments", "get", B, I],
        "GET",
        &format!("businesses/{B}/employments/{I}"),
        None,
        Some(employment()),
    );
    check(
        &[
            "employments",
            "update",
            B,
            I,
            "--monthly-gross-pay-pence",
            "310000",
        ],
        "PATCH",
        &format!("businesses/{B}/employments/{I}"),
        Some(json!({"monthly_gross_pay_pence":310000})),
        Some(employment()),
    );
    check(
        &[
            "employments",
            "tax-code-notice",
            B,
            I,
            "--tax-year-start",
            "2026",
            "--tax-code",
            "1257L",
            "cumulative",
            "--previous-taxable-pay-pence",
            "100000",
            "--previous-tax-paid-pence",
            "-20",
        ],
        "PATCH",
        &format!("businesses/{B}/employments/{I}"),
        Some(
            json!({"tax_code_notice":{"tax_year_start":2026,"tax_code":"1257L","tax_basis":"cumulative","previous_employment":{"taxable_pay_pence":100000,"tax_paid_pence":-20}}}),
        ),
        Some(employment()),
    );
}
#[test]
fn payroll_run_commands_preserve_saved_results_and_updates() {
    let password = password_file();
    check(
        &[
            "payroll-runs",
            "create",
            B,
            "--paye-scheme-id",
            P,
            "--pay-schedule-id",
            P,
            "--payment-date",
            "2026-09-30",
        ],
        "POST",
        &format!("businesses/{B}/payroll-runs"),
        Some(json!({"paye_scheme_id":P,"pay_schedule_id":P,"payment_date":"2026-09-30"})),
        Some(run()),
    );
    check(
        &[
            "payroll-runs",
            "set-late-reporting-reason",
            B,
            P,
            "--expected-version",
            "0",
            "--reason",
            "G",
        ],
        "PUT",
        &format!("businesses/{B}/payroll-runs/{P}/late-reporting-reason"),
        Some(json!({"expected_version":0,"late_reporting_reason":"G"})),
        Some(json!({"version":1})),
    );
    check(
        &["payroll-runs", "filing-review", B, P],
        "GET",
        &format!("businesses/{B}/payroll-runs/{P}/filing-review"),
        None,
        Some(
            json!({"version":1,"irmark":"review-mark","late_reporting_reason":"G","people":[],"calculation":calculation()}),
        ),
    );
    check(
        &["payroll-runs", "get", B, P],
        "GET",
        &format!("businesses/{B}/payroll-runs/{P}"),
        None,
        Some(finalised()),
    );
    check(
        &[
            "payroll-runs",
            "finalize",
            B,
            P,
            "--expected-irmark",
            "review-mark",
            "--expected-version",
            "1",
            "--sender-id",
            "sender",
            "--password-file",
            password.path().to_str().unwrap(),
        ],
        "POST",
        &format!("businesses/{B}/payroll-runs/{P}/finalize"),
        Some(
            json!({"expected_version":1,"sender_id":"sender","password":"secret","expected_irmark":"review-mark"}),
        ),
        Some(finalised()),
    );
    check(
        &[
            "payroll-runs",
            "update-payment",
            B,
            P,
            I,
            "--gross-pay-pence",
            "150000",
        ],
        "PATCH",
        &format!("businesses/{B}/payroll-runs/{P}/employments/{I}"),
        Some(json!({"gross_pay_pence":150000})),
        None,
    );
    check(
        &["payroll-runs", "discard", B, P],
        "DELETE",
        &format!("businesses/{B}/payroll-runs/{P}"),
        None,
        None,
    );
}
#[test]
fn rollover_uses_carry_forward_and_preserves_api_errors() {
    let password = password_file();
    let args = [
        "paye-schemes",
        "rollover",
        B,
        P,
        "--tax-year-start",
        "2026",
        "--employment-allowance",
        "not_claiming",
        "--expected-generation",
        "0",
        "--sender-id",
        "sender",
        "--password-file",
        password.path().to_str().unwrap(),
    ];
    check(
        &args,
        "POST",
        &format!("businesses/{B}/paye-schemes/{P}/rollover"),
        Some(
            json!({"expected_generation":0,"sender_id":"sender","password":"secret","tax_year_start":2026,"employment_allowance":"not_claiming"}),
        ),
        Some(
            json!({"id":I,"paye_scheme_id":P,"version":1,"created_at":DATE,"from_tax_year_start":2025,"tax_year_start":2026,"employment_allowance":"not_claiming","status":"in_progress","progress":{"phase":"final_fps","final_fps":{"attempt_id":I,"attempt_count":1,"status":"pending","message":null}},"preparation_failure":null,"available_actions":[]}),
        ),
    );
    let (output,_)=request(&args,409,"application/problem+json",br#"{"type":"https://api.opsd.sh/problems/conflict","title":"Conflict","status":409,"detail":"discard outstanding drafts first","category":"request"}"#);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("discard outstanding drafts first"));
}
#[test]
fn payment_list_uses_saved_net_pay_and_employee_names() {
    let employees = json!([{"id":U,"forenames":["Jamie","Lee"],"surname":"Morgan","created_at":DATE,"title":null,"passport_number":null,"national_insurance_number":null,"date_of_birth":"1985-05-05","sex":"M","address":{"type":"uk","lines":["1 Example Road"],"postcode":"SW1A 1AA"}}]);
    for state in [
        json!({"status":"accepted"}),
        json!({"status":"finalized","submission":{"attempt_id":I,"attempt_count":1,
            "recorded_at":DATE,"initial_outcome_at":DATE,"business_outcome_at":null,"status":"pending"}}),
        json!({"status":"finalized","submission":{"attempt_id":I,"attempt_count":1,
            "recorded_at":DATE,"initial_outcome_at":DATE,"business_outcome_at":DATE,
            "status":"rejected","reason":{"code":"validation_failed","message":"Check payroll details"}}}),
    ] {
        let mut payroll = finalised();
        payroll["revision_id"] = json!(I);
        payroll
            .as_object_mut()
            .unwrap()
            .extend(state.as_object().unwrap().clone());
        let responses = [payroll, json!([employment()]), employees.clone()]
            .into_iter()
            .map(|v| {
                (
                    200,
                    "application/json".to_owned(),
                    v.to_string().into_bytes(),
                )
            })
            .collect();
        let (output, requests) = requests(&["payroll-runs", "payments", B, P], responses);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(requests.len(), 3);
        let mut expected = json!({"payroll_run_id":P,"revision_id":I,"payment_date":"2026-09-30",
            "payments":[{"employment_id":I,"employee_id":U,"forenames":["Jamie","Lee"],"surname":"Morgan","net_pay_pence":300000}],"total_net_pay_pence":300000});
        expected
            .as_object_mut()
            .unwrap()
            .extend(state.as_object().unwrap().clone());
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            expected
        );
    }
    let mut draft = run();
    draft["employment_ids"] = json!([I]);
    draft["payments"] = json!([]);
    draft["calculation"] = Value::Null;
    let (output, _) = request(
        &["payroll-runs", "payments", B, P],
        200,
        "application/json",
        draft.to_string().as_bytes(),
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("finalised run"));
}

#[test]
fn payroll_actions_send_explicit_versions_and_only_required_credentials() {
    let password = password_file();
    for (action, extra, body) in [
        (
            "retry",
            vec![
                "--sender-id",
                "sender",
                "--password-file",
                password.path().to_str().unwrap(),
            ],
            json!({"expected_version":7,"sender_id":"sender","password":"secret"}),
        ),
        ("reopen", vec![], json!({"expected_version":7})),
        ("cancel", vec![], json!({"expected_version":7})),
        (
            "resume",
            vec!["polling"],
            json!({"expected_version":7,"action":"polling"}),
        ),
        (
            "resume",
            vec![
                "reconciliation",
                "--password-file",
                password.path().to_str().unwrap(),
            ],
            json!({"expected_version":7,"action":"reconciliation","password":"secret"}),
        ),
    ] {
        let mut args = vec!["payroll-runs", action, B, P, "--expected-version", "7"];
        args.extend(extra);
        check(
            &args,
            "POST",
            &format!("businesses/{B}/payroll-runs/{P}/{action}"),
            Some(body),
            Some(finalised()),
        );
    }
}

#[test]
fn hours_only_update_and_nullable_employee_updates_preserve_intent() {
    check(
        &[
            "payroll-runs",
            "update-payment",
            B,
            P,
            I,
            "--normal-weekly-hours-band",
            "other",
        ],
        "PATCH",
        &format!("businesses/{B}/payroll-runs/{P}/employments/{I}"),
        Some(json!({"normal_weekly_hours_band":"other"})),
        None,
    );
    let employee = json!({"id":U,"forenames":["Jamie"],"surname":"Morgan","created_at":DATE,"title":null,"passport_number":null,"national_insurance_number":null,"date_of_birth":"1985-05-05","sex":"M","address":{"type":"uk","lines":["1 Example Road"],"postcode":"SW1A 1AA"}});
    check(
        &["employees", "update", B, U, "--clear-passport-number"],
        "PATCH",
        &format!("businesses/{B}/employees/{U}"),
        Some(json!({"passport_number":null})),
        Some(employee),
    );
}

#[test]
fn hmrc_wait_is_reported_without_automatically_retrying() {
    let (output,_)=request(&["payroll-runs","resume",B,P,"--expected-version","7","polling"],409,"application/problem+json\r\nRetry-After: 42",br#"{"type":"https://api.opsd.sh/problems/conflict","title":"Conflict","status":409,"detail":"HMRC requires a wait before polling again","category":"request"}"#);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("HMRC requires a wait"));
    assert!(stderr.contains("42 seconds"));
}

#[test]
fn tax_code_notice_can_update_payroll_settings_in_one_request() {
    for basis in ["cumulative", "non-cumulative"] {
        let notice = json!({
            "tax_year_start": 2026,
            "tax_code": "1257L",
            "tax_basis": basis.replace('-', "_"),
        });
        check(
            &[
                "employments",
                "tax-code-notice",
                B,
                I,
                "--tax-year-start",
                "2026",
                "--tax-code",
                "1257L",
                "--monthly-gross-pay-pence",
                "310000",
                "--ni-category",
                "C",
                "--normal-weekly-hours-band",
                "sixteen_to_less_than_24",
                basis,
            ],
            "PATCH",
            &format!("businesses/{B}/employments/{I}"),
            Some(json!({
                "tax_code_notice": notice,
                "monthly_gross_pay_pence": 310000,
                "ni_category": "C",
                "normal_weekly_hours_band": "sixteen_to_less_than_24",
            })),
            Some(employment()),
        );
    }
}

#[test]
fn discard_unused_employment() {
    check(
        &["employments", "discard", B, I],
        "DELETE",
        &format!("businesses/{B}/employments/{I}"),
        None,
        None,
    );
}

fn employment_import() -> Value {
    json!({
        "employee_id": U, "paye_scheme_id": P, "pay_schedule_id": P, "start_date": "2020-05-01",
        "ni_category":"A", "student_loan":"not_applicable","postgraduate_loan":"not_applicable",
        "normal_weekly_hours_band":"thirty_or_more","monthly_gross_pay_pence":300000,
        "payroll_import":{
            "payroll_id":"00042","tax_year_start":2026,"last_payment_date":"2026-10-30",
            "tax_code":"BR","tax_treatment":{"basis":"non_cumulative"},
            "gross_pay_pence":900000,"taxable_pay_pence":920000,"income_tax_pence":184000,"net_pay_pence":669152,
            "ni":{"gross_earnings_pence":900000,"employee_ni_pence":46848,"employer_ni_pence":116235,
                  "at_lel_pence":167700,"above_lel_to_pt_pence":146700,"above_pt_to_uel_pence":585600}
        }
    })
}

#[test]
fn import_employment_preserves_payroll_id_and_opening_figures() {
    let body = employment_import();
    let file = tempfile::NamedTempFile::new().unwrap();
    serde_json::to_writer(file.as_file(), &body).unwrap();
    let mut saved = employment();
    saved["payroll_id"] = json!("00042");
    saved["last_external_payment_date"] = json!("2026-10-30");
    saved["starter_information"] = Value::Null;
    saved["reporting_starter_declaration"] = Value::Null;
    check(
        &[
            "employments",
            "import",
            B,
            "--file",
            file.path().to_str().unwrap(),
        ],
        "POST",
        &format!("businesses/{B}/employments"),
        Some(body),
        Some(saved),
    );
}

#[test]
fn generated_payroll_id_reuses_the_key_after_an_uncertain_response() {
    let mut body = employment_import();
    let import = body["payroll_import"].as_object_mut().unwrap();
    import.remove("payroll_id");
    import.insert("generate_payroll_id".into(), json!(true));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("employment.json");
    std::fs::write(&path, body.to_string()).unwrap();
    let args = ["employments", "import", B, "--file", path.to_str().unwrap()];
    let (first, sent) = request(&args, 502, "text/plain", b"upstream unavailable");
    assert!(!first.status.success());
    let key_file = dir.path().join("employment.json.opsctl-key");
    let key = std::fs::read_to_string(&key_file).unwrap();
    let key = uuid::Uuid::parse_str(key.trim()).unwrap();
    body["payroll_import"]["idempotency_key"] = json!(key.to_string());
    let first_body: Value = serde_json::from_str(sent.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(first_body, body);
    let mut saved = employment();
    saved["payroll_id"] = json!(I.replace('-', ""));
    saved["last_external_payment_date"] = json!("2026-10-30");
    saved["starter_information"] = Value::Null;
    saved["reporting_starter_declaration"] = Value::Null;
    check(
        &args,
        "POST",
        &format!("businesses/{B}/employments"),
        Some(body.clone()),
        Some(saved.clone()),
    );

    // An explicit key from another client survives a retry without any local key file.
    let copy = dir.path().join("explicit.json");
    std::fs::write(&copy, body.to_string()).unwrap();
    check(
        &["employments", "import", B, "--file", copy.to_str().unwrap()],
        "POST",
        &format!("businesses/{B}/employments"),
        Some(body),
        Some(saved),
    );
    assert!(!copy.with_added_extension("opsctl-key").exists());
}

#[test]
fn read_and_amend_payroll_import() {
    let path = format!("businesses/{B}/employments/{I}/payroll-import");
    let opening = json!({"payroll_id":"00024","tax_year_start":2026,"last_payment_date":"2026-08-31",
        "gross_pay_pence":0,"taxable_pay_pence":0,"net_pay_pence":0,"income_tax_pence":0,
        "ni":{"gross_earnings_pence":0,"employee_ni_pence":0,"employer_ni_pence":0,"at_lel_pence":0,"above_lel_to_pt_pence":0,"above_pt_to_uel_pence":0},"director_history":null});
    check(
        &["employments", "get-import", B, I],
        "GET",
        &path,
        None,
        Some(opening.clone()),
    );
    check(
        &["employments", "amend-import", B, I, "--payroll-id", "00024"],
        "PATCH",
        &path,
        Some(json!({"payroll_id":"00024"})),
        Some(opening.clone()),
    );
    let file = tempfile::NamedTempFile::new().unwrap();
    let changes = json!({"last_payment_date":"2026-08-31","director_history":null});
    serde_json::to_writer(file.as_file(), &changes).unwrap();
    check(
        &[
            "employments",
            "amend-import",
            B,
            I,
            "--file",
            file.path().to_str().unwrap(),
        ],
        "PATCH",
        &path,
        Some(changes),
        Some(opening),
    );
}

fn payslip_descriptor(url: String) -> Value {
    json!({
        "url": url, "filename": "payslip.pdf", "mime_type": "application/pdf",
        "expires_at": "2026-10-31T10:10:00Z"
    })
}

#[test]
fn payslip_download_uses_the_api_origin_without_forwarding_the_api_credential() {
    let token = "a".repeat(64);
    let path = format!("businesses/{B}/payroll-runs/{P}/employments/{I}/payslip");
    let args = ["payroll-runs", "payslip", B, P, I];
    let mut expected = Value::Null;
    let (output, requests) = requests_with_base_url(&args, |base| {
        expected = payslip_descriptor(format!("{base}downloads/{token}"));
        vec![(
            200,
            "application/json".into(),
            expected.to_string().into_bytes(),
        )]
    });
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(requests[0].starts_with(&format!("GET /v1/{path} HTTP/1.1")));
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        expected
    );

    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("payslip.pdf");
    let mut file_args = args.to_vec();
    file_args.extend(["--output", file.to_str().unwrap()]);

    let foreign =
        payslip_descriptor(format!("https://other.example/downloads/{token}")).to_string();
    for command in [args.as_slice(), file_args.as_slice()] {
        let (output, _) = request(command, 200, "application/json", foreign.as_bytes());
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("invalid payslip download link"), "{error}");
        assert!(!error.contains(&token));
        assert!(!file.exists());
    }

    let (output, requests) = requests_with_base_url(&file_args, |base| {
        vec![
            (
                200,
                "application/json".into(),
                payslip_descriptor(format!("{base}downloads/{token}"))
                    .to_string()
                    .into_bytes(),
            ),
            (200, "application/pdf".into(), b"%PDF-test".to_vec()),
        ]
    });
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(requests[1].starts_with(&format!("GET /downloads/{token} HTTP/1.1")));
    assert_eq!(std::fs::read(&file).unwrap(), b"%PDF-test");
}

#[test]
fn payslip_download_reports_the_failure_without_saving_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("payslip.pdf");
    let args = [
        "payroll-runs",
        "payslip",
        B,
        P,
        I,
        "--output",
        file.to_str().unwrap(),
    ];
    let token = "private-download-token";

    for (status, content_type, body, expected) in [
        (
            404,
            "application/problem+json",
            "expired",
            "Payslip link expired or could not be found. Request a fresh link.",
        ),
        (
            503,
            "application/problem+json",
            "unavailable",
            "Payslip download temporarily unavailable. Try again shortly.",
        ),
        (
            200,
            "text/plain",
            "%PDF-",
            "The download returned an invalid PDF.",
        ),
        (
            200,
            "application/pdf",
            "invalid",
            "The download returned an invalid PDF.",
        ),
        (
            403,
            "text/plain",
            "forbidden",
            "Payslip download returned HTTP 403.",
        ),
    ] {
        let (output, _) = requests_with_base_url(&args, |base| {
            let link = payslip_descriptor(format!("{base}downloads/{token}"));
            vec![
                (
                    200,
                    "application/json".into(),
                    link.to_string().into_bytes(),
                ),
                (
                    status,
                    content_type.into(),
                    format!("{body} {token}").into_bytes(),
                ),
            ]
        });
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.trim_end().ends_with(expected), "{stderr}");
        assert!(!stderr.contains(token));
        assert!(!file.exists());
    }
}

#[test]
fn batch_payslip_export_returns_an_id_then_downloads_the_ready_zip() {
    let path = format!("businesses/{B}/payroll-runs/{P}/payslip-exports");
    let receipt = json!({"export_id": I});
    let (out, sent) = request(
        &["payroll-runs", "request-payslip-export", B, P],
        202,
        "application/json",
        receipt.to_string().as_bytes(),
    );
    assert!(out.status.success());
    assert!(sent.starts_with(&format!("POST /v1/{path} HTTP/1.1")));
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        receipt
    );

    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("run.zip");
    let args = ["payroll-runs", "get-payslip-export", B, P, I];
    for status in ["preparing", "failed", "expired"] {
        let body = json!({"status":status});
        let (out, _) = request(&args, 200, "application/json", body.to_string().as_bytes());
        assert!(out.status.success());
        assert_eq!(serde_json::from_slice::<Value>(&out.stdout).unwrap(), body);
    }

    let mut save_args = args.to_vec();
    save_args.extend(["--output", file.to_str().unwrap()]);
    let token = "b".repeat(64);
    let zip = b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    let (out, calls) = requests_with_base_url(&save_args, |base| {
        let body = json!({"status":"ready","download":{
            "url":format!("{base}downloads/{token}"), "mime_type":"application/zip",
            "filename":"payslips.zip", "expires_at":"2026-11-24T18:00:00Z"}});
        vec![
            (
                200,
                "application/json".into(),
                body.to_string().into_bytes(),
            ),
            (200, "application/zip".into(), zip.to_vec()),
        ]
    });
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(calls[0].starts_with(&format!("GET /v1/{path}/{I} HTTP/1.1")));
    assert!(calls[1].starts_with(&format!("GET /downloads/{token} HTTP/1.1")));
    assert!(!calls[1].to_lowercase().contains("authorization:"));
    assert_eq!(std::fs::read(&file).unwrap(), zip);
}

#[test]
fn invalid_zip_download_leaves_no_output_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("payslips.zip");
    let args = [
        "payroll-runs",
        "get-payslip-export",
        B,
        P,
        I,
        "--output",
        path.to_str().unwrap(),
    ];
    let (out, _) = requests_with_base_url(&args, |base| {
        let body = json!({"status":"ready","download":{"url":format!("{base}downloads/opaque"),
            "filename":"run.zip","mime_type":"application/zip","expires_at":"2026-11-24T18:00:00Z"}});
        vec![
            (
                200,
                "application/json".into(),
                body.to_string().into_bytes(),
            ),
            (200, "application/zip".into(), b"truncated".to_vec()),
        ]
    });
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("invalid ZIP"));
    assert_eq!(directory.path().read_dir().unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn ctrl_c_removes_a_partially_downloaded_payslip_zip() {
    use std::{
        fs,
        io::Write,
        net::TcpListener,
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    use support::http::{authenticated_cli, receive_request};

    fn wait_until(message: &str, mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !ready() {
            assert!(Instant::now() < deadline, "{message}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    let directory = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base_url = format!("http://{}/", listener.local_addr().unwrap());
    let (_config, mut cli) = authenticated_cli(&base_url);
    let mut child = cli
        .args(["payroll-runs", "get-payslip-export", B, P, I, "--output"])
        .arg(directory.path().join("payslips.zip"))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let status = json!({
        "status": "ready",
        "download": {
            "url": format!("{base_url}downloads/opaque"),
            "mime_type": "application/zip",
            "filename": "payslips.zip",
            "expires_at": "2099-01-01T00:00:00Z"
        }
    })
    .to_string();
    let (mut api, _) = receive_request(&listener);
    write!(
        api,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{status}",
        status.len()
    )
    .unwrap();
    let (mut download, _) = receive_request(&listener);
    download
        .write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\n\
          Content-Length: 8192\r\n\r\nPK\x03\x04partial payslip",
        )
        .unwrap();

    wait_until("no ZIP bytes reached disk", || {
        fs::read_dir(directory.path())
            .unwrap()
            .any(|file| file.unwrap().metadata().unwrap().len() > 0)
    });
    assert!(
        Command::new("kill")
            .arg("-INT")
            .arg(child.id().to_string())
            .status()
            .unwrap()
            .success()
    );
    wait_until("opsctl did not exit on Ctrl+C", || {
        child.try_wait().unwrap().is_some()
    });
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(130));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Payslip ZIP download cancelled."));
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[test]
fn scheme_update_and_delete_use_the_reviewed_generation() {
    let path = format!("businesses/{B}/paye-schemes/{P}");
    check(
        &[
            "paye-schemes",
            "update",
            B,
            P,
            "--expected-generation",
            "5",
            "--name",
            "Monthly",
            "--clear-utr",
        ],
        "PATCH",
        &path,
        Some(json!({"expected_generation":5,"name":"Monthly","utr":null})),
        Some(scheme()),
    );
    check(
        &[
            "paye-schemes",
            "update",
            B,
            P,
            "--expected-generation",
            "6",
            "--employer-type",
            "sole_trader",
            "--utr",
            "0123456789",
            "--employer-reference",
            "635/A635",
            "--accounts-office-reference",
            "635PC00000000",
            "--employment-allowance",
            "claiming",
        ],
        "PATCH",
        &path,
        Some(
            json!({"expected_generation":6,"employer_type":"sole_trader","utr":"0123456789",
        "employer_reference":"635/A635","accounts_office_reference":"635PC00000000","employment_allowance":"claiming"}),
        ),
        Some(scheme()),
    );
    check(
        &["paye-schemes", "delete", B, P, "--expected-generation", "7"],
        "DELETE",
        &format!("{path}?expected_generation=7"),
        None,
        None,
    );
}

#[test]
fn employee_identifier_checks_share_one_patch_and_preserve_missing_vs_omitted() {
    let employee = json!({"id":U,"forenames":["Jamie"],"surname":"Morgan","created_at":DATE,"title":null,"passport_number":null,"national_insurance_number":null,"date_of_birth":"1985-05-05","sex":"M","address":{"type":"uk","lines":["1 Example Road"],"postcode":"SW1A 1AA"}});
    let path = format!("businesses/{B}/employees/{U}");
    check(
        &[
            "employees",
            "update",
            B,
            U,
            "--passport-number",
            "001234",
            "--expected-passport-number",
            "005678",
            "--national-insurance-number",
            "AB123456C",
            "--expect-no-national-insurance-number",
        ],
        "PATCH",
        &path,
        Some(
            json!({"passport_number":"001234","expected_passport_number":"005678",
        "national_insurance_number":"AB123456C","expected_national_insurance_number":null}),
        ),
        Some(employee.clone()),
    );
    check(
        &[
            "employees",
            "update",
            B,
            U,
            "--clear-national-insurance-number",
            "--expected-national-insurance-number",
            "AB123456C",
            "--passport-number",
            "007",
            "--expect-no-passport-number",
        ],
        "PATCH",
        &path,
        Some(
            json!({"passport_number":"007","expected_passport_number":null,"national_insurance_number":null,
        "expected_national_insurance_number":"AB123456C"}),
        ),
        Some(employee),
    );
}
