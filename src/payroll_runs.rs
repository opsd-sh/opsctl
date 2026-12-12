//! Commands for payroll runs belonging to a business.

use clap::Subcommand;
use opsd::{
    OpsdClient,
    types::{
        BusinessId, CreatePayrollRunRequest, EmploymentId, NonNegativePence, PayScheduleId,
        PayeSchemeId, PayrollPaymentDate, PayrollRunId, UpdatePayrollPaymentRequest,
    },
};

use crate::{
    hmrc_credentials::{HmrcCredentials, read_password},
    print_json,
};
use opsd::types::*;
use std::path::{Path, PathBuf};

#[derive(Debug, Subcommand)]
pub(crate) enum PayrollRunsCommand {
    /// List a business's payroll runs.
    List {
        /// Public ID of the business.
        business_id: BusinessId,
    },
    /// Create a draft payroll run.
    Create {
        /// Public ID of the business.
        business_id: BusinessId,
        /// Public ID of the PAYE scheme.
        #[arg(long)]
        paye_scheme_id: PayeSchemeId,
        #[arg(long)]
        pay_schedule_id: PayScheduleId,
        /// Contractual payment date in YYYY-MM-DD format.
        #[arg(long)]
        payment_date: PayrollPaymentDate,
    },
    /// Get a payroll run and its included employments.
    Get {
        /// Public ID of the business.
        business_id: BusinessId,
        /// Public ID of the payroll run.
        payroll_run_id: PayrollRunId,
    },
    /// Include an employment in a draft payroll run.
    IncludeEmployment {
        /// Public ID of the business.
        business_id: BusinessId,
        /// Public ID of the payroll run.
        payroll_run_id: PayrollRunId,
        /// Public ID of the employment to include.
        employment_id: EmploymentId,
    },
    /// Exclude an employment from a draft payroll run.
    ExcludeEmployment {
        /// Public ID of the business.
        business_id: BusinessId,
        /// Public ID of the payroll run.
        payroll_run_id: PayrollRunId,
        /// Public ID of the employment to exclude.
        employment_id: EmploymentId,
    },
    /// Set or clear the late-reporting reason on a draft or reopened pay run.
    SetLateReportingReason {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        #[arg(long)]
        expected_version: u64,
        #[arg(long, required_unless_present = "clear", conflicts_with = "clear")]
        reason: Option<LateReportingReason>,
        #[arg(long)]
        clear: bool,
    },
    /// Calculate a draft or reopened run and review its figures, saved reason and IRmark.
    FilingReview {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
    },
    /// Finalize a payroll run.
    Finalize {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        #[arg(long)]
        expected_version: u64,
        /// IRmark from the filing review you approved.
        #[arg(long)]
        expected_irmark: String,
        #[command(flatten)]
        credentials: HmrcCredentials,
    },
    /// Read immutable revisions, submission attempts and actions.
    History {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
    },
    /// Start another submission attempt when the saved state permits it.
    Retry {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        #[arg(long)]
        expected_version: u64,
        #[command(flatten)]
        credentials: HmrcCredentials,
    },
    /// Reopen rejected payroll for correction, when allowed.
    Reopen {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        #[arg(long)]
        expected_version: u64,
    },
    /// Cancel an eligible run, preserving its history.
    Cancel {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        #[arg(long)]
        expected_version: u64,
    },
    /// Resume a paused polling or reconciliation operation.
    Resume {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        #[arg(long)]
        expected_version: u64,
        #[command(subcommand)]
        action: ResumeArgs,
    },
    /// Override one draft payment. Does not change the employment's monthly default.
    UpdatePayment {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        employment_id: EmploymentId,
        #[arg(long)]
        gross_pay_pence: Option<NonNegativePence>,
        #[arg(long)]
        normal_weekly_hours_band: Option<NormalWeeklyHoursBand>,
        /// For an AL director, true for the last expected payment this tax year or directorship, false for a regular payment.
        #[arg(long, action = clap::ArgAction::Set)]
        final_director_payment: Option<bool>,
    },
    /// Delete a draft payroll run. Finalised runs cannot be discarded.
    Discard {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
    },
    /// Request a ZIP of all payslips in an accepted run and print its export ID.
    RequestPayslipExport {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
    },
    /// Check an export. Use --output to download a ready ZIP to a new file.
    GetPayslipExport {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        export_id: PayslipExportId,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Download one payslip from an HMRC-accepted run. Omit --output to print a private expiring link.
    Payslip {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
        employment_id: EmploymentId,
        /// Save the PDF to a new owner-only file.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// List employees and their saved net amounts to pay for a finalised run.
    Payments {
        business_id: BusinessId,
        payroll_run_id: PayrollRunId,
    },
}

/// Executes a payroll-run command against the authenticated public API.
pub(crate) async fn execute(
    client: &OpsdClient,
    command: PayrollRunsCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        PayrollRunsCommand::List { business_id } => {
            print_json(&client.list_payroll_runs(business_id).await?)?
        }
        PayrollRunsCommand::Create {
            business_id,
            paye_scheme_id,
            pay_schedule_id,
            payment_date,
        } => print_json(
            &client
                .create_payroll_run(
                    business_id,
                    &CreatePayrollRunRequest {
                        paye_scheme_id,
                        pay_schedule_id,
                        payment_date,
                    },
                )
                .await?,
        )?,
        PayrollRunsCommand::Get {
            business_id,
            payroll_run_id,
        } => print_json(&client.get_payroll_run(business_id, payroll_run_id).await?)?,
        PayrollRunsCommand::IncludeEmployment {
            business_id,
            payroll_run_id,
            employment_id,
        } => {
            client
                .include_payroll_run_employment(business_id, payroll_run_id, employment_id)
                .await?;
        }
        PayrollRunsCommand::ExcludeEmployment {
            business_id,
            payroll_run_id,
            employment_id,
        } => {
            client
                .exclude_payroll_run_employment(business_id, payroll_run_id, employment_id)
                .await?;
        }
        PayrollRunsCommand::SetLateReportingReason {
            business_id,
            payroll_run_id,
            expected_version,
            reason,
            ..
        } => {
            let version = client
                .set_payroll_run_late_reporting_reason(
                    business_id,
                    payroll_run_id,
                    expected_version,
                    reason,
                )
                .await?;
            print_json(&serde_json::json!({"version":version}))?;
        }
        PayrollRunsCommand::FilingReview {
            business_id,
            payroll_run_id,
        } => print_json(
            &client
                .review_payroll_filing(business_id, payroll_run_id)
                .await?,
        )?,
        PayrollRunsCommand::Finalize {
            business_id,
            payroll_run_id,
            expected_version,
            expected_irmark,
            credentials,
        } => print_json(
            &client
                .finalize_payroll_run(
                    business_id,
                    payroll_run_id,
                    &FinalizePayrollRunRequest {
                        expected_irmark,
                        expected_version,
                        sender_id: credentials.sender_id,
                        password: read_password(&credentials.password_file)?,
                    },
                )
                .await?,
        )?,
        PayrollRunsCommand::Retry {
            business_id,
            payroll_run_id,
            expected_version,
            credentials,
        } => print_json(
            &client
                .retry_payroll_run(
                    business_id,
                    payroll_run_id,
                    &RetryPayrollRunRequest {
                        expected_version,
                        sender_id: credentials.sender_id,
                        password: read_password(&credentials.password_file)?,
                    },
                )
                .await?,
        )?,
        PayrollRunsCommand::Reopen {
            business_id,
            payroll_run_id,
            expected_version,
        } => print_json(
            &client
                .reopen_payroll_run(
                    business_id,
                    payroll_run_id,
                    &VersionedActionRequest { expected_version },
                )
                .await?,
        )?,
        PayrollRunsCommand::Cancel {
            business_id,
            payroll_run_id,
            expected_version,
        } => print_json(
            &client
                .cancel_payroll_run(
                    business_id,
                    payroll_run_id,
                    &VersionedActionRequest { expected_version },
                )
                .await?,
        )?,
        PayrollRunsCommand::History {
            business_id,
            payroll_run_id,
        } => print_json(
            &client
                .get_payroll_run_history(business_id, payroll_run_id)
                .await?,
        )?,
        PayrollRunsCommand::Resume {
            business_id,
            payroll_run_id,
            expected_version,
            action,
        } => {
            let request = match action {
                ResumeArgs::Polling => ResumePayrollRunRequest::Polling { expected_version },
                ResumeArgs::Reconciliation { password_file } => {
                    ResumePayrollRunRequest::Reconciliation {
                        expected_version,
                        password: read_password(&password_file)?,
                    }
                }
            };
            print_json(
                &client
                    .resume_payroll_run(business_id, payroll_run_id, &request)
                    .await?,
            )?;
        }
        PayrollRunsCommand::UpdatePayment {
            business_id,
            payroll_run_id,
            employment_id,
            gross_pay_pence,
            normal_weekly_hours_band,
            final_director_payment,
        } => {
            let request = match (gross_pay_pence, normal_weekly_hours_band, final_director_payment) {
                (gross_pay_pence, normal_weekly_hours_band, Some(final_director_payment)) => {
                    UpdatePayrollPaymentRequest::DirectorPayment {
                        final_director_payment,
                        gross_pay_pence,
                        normal_weekly_hours_band,
                    }
                }
                (Some(gross_pay_pence), normal_weekly_hours_band, None) => {
                    UpdatePayrollPaymentRequest::GrossPay {
                        gross_pay_pence,
                        normal_weekly_hours_band,
                    }
                }
                (None, Some(normal_weekly_hours_band), None) => UpdatePayrollPaymentRequest::HoursBand {
                    normal_weekly_hours_band,
                },
                (None, None, None) => return Err("supply gross pay, normal weekly hours band or the final director payment decision".into()),
            };
            client
                .update_payroll_payment(business_id, payroll_run_id, employment_id, &request)
                .await?
        }
        PayrollRunsCommand::Discard {
            business_id,
            payroll_run_id,
        } => {
            client
                .discard_payroll_run(business_id, payroll_run_id)
                .await?
        }
        PayrollRunsCommand::RequestPayslipExport {
            business_id,
            payroll_run_id,
        } => print_json(
            &client
                .request_payslip_export(business_id, payroll_run_id)
                .await?,
        )?,
        PayrollRunsCommand::GetPayslipExport {
            business_id,
            payroll_run_id,
            export_id,
            output,
        } => {
            let status = client
                .get_payslip_export(business_id, payroll_run_id, export_id)
                .await?;
            if let Some(path) = output {
                let download = match status {
                    PayslipExportStatus::Ready { download } => download,
                    PayslipExportStatus::Preparing => {
                        return Err("Payslip export is preparing. Check again shortly.".into());
                    }
                    PayslipExportStatus::Failed => {
                        return Err("Payslip export failed. Request a new export.".into());
                    }
                    PayslipExportStatus::Expired => {
                        return Err("Payslip export expired. Request a new export.".into());
                    }
                };
                tokio::select! {
                    // Register Ctrl+C before the download creates its temporary file.
                    biased;
                    signal = tokio::signal::ctrl_c() => {
                        signal?;
                        return Err(PayslipDownloadCancelled.into());
                    }
                    result = save_payslip_zip(client, &download, &path) => result?,
                }
                eprintln!("Saved ZIP to {}", path.display());
            } else {
                print_json(&status)?;
            }
        }
        PayrollRunsCommand::Payslip {
            business_id,
            payroll_run_id,
            employment_id,
            output,
        } => {
            let link = client
                .request_payslip(business_id, payroll_run_id, employment_id)
                .await?;
            if let Some(path) = output {
                let pdf = client.fetch_payslip_pdf(&link).await?;
                crate::billing::save_pdf(&path, &pdf)?;
            } else {
                print_json(&link)?;
            }
        }
        PayrollRunsCommand::Payments {
            business_id,
            payroll_run_id,
        } => {
            let result = client.get_payroll_run(business_id, payroll_run_id).await?;
            if !matches!(
                result.details.run.status,
                PayrollRunStatus::Finalized { .. } | PayrollRunStatus::Accepted
            ) {
                return Err(
                    "payment lists require a finalised run; use filing-review for a draft".into(),
                );
            }
            let calculation = result
                .details
                .calculation
                .ok_or("this historical run has no saved calculation")?;
            let employments = client.list_employments(business_id).await?.employments;
            let employees = client.list_employees(business_id).await?.employees;
            let mut payments = Vec::new();
            for payment in calculation.payments {
                let employment = employments
                    .iter()
                    .find(|e| e.id == payment.employment_id)
                    .ok_or("payment employment was not found")?;
                let employee = employees
                    .iter()
                    .find(|e| e.id == employment.employee_id)
                    .ok_or("payment employee was not found")?;
                payments.push(PaymentListEntry {
                    employment_id: employment.id,
                    employee_id: employee.id,
                    forenames: employee
                        .forenames
                        .as_slice()
                        .iter()
                        .map(ToString::to_string)
                        .collect(),
                    surname: employee.surname.to_string(),
                    net_pay_pence: payment.amounts.net_pay_pence,
                });
            }
            print_json(&PaymentList {
                payroll_run_id,
                payment_date: calculation.payment_date,
                revision_id: result.details.run.revision_id,
                status: result.details.run.status,
                payments,
                total_net_pay_pence: calculation.totals.net_pay_pence,
            })?;
        }
    }

    Ok(())
}

#[derive(Debug, thiserror::Error)]
#[error("Payslip ZIP download cancelled.")]
pub(crate) struct PayslipDownloadCancelled;

async fn save_payslip_zip(
    client: &OpsdClient,
    download: &PayslipDownload,
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut temporary = crate::billing::temporary_output(path)?;
    client
        .write_payslip_zip(download, temporary.as_file_mut())
        .await?;
    crate::billing::persist_output(temporary, path)?;
    Ok(())
}

#[derive(Debug, Subcommand)]
pub(crate) enum ResumeArgs {
    Polling,
    Reconciliation {
        /// HMRC password file, or - for stdin, for the original sender.
        #[arg(long)]
        password_file: PathBuf,
    },
}

/// Export the saved amounts with the revision and its observed submission state.
#[derive(serde::Serialize)]
struct PaymentList {
    payroll_run_id: PayrollRunId,
    payment_date: PayrollPaymentDate,
    revision_id: Option<PayrollRevisionId>,
    #[serde(flatten)]
    status: PayrollRunStatus,
    payments: Vec<PaymentListEntry>,
    total_net_pay_pence: i64,
}

#[derive(serde::Serialize)]
struct PaymentListEntry {
    employment_id: EmploymentId,
    employee_id: EmployeeId,
    forenames: Vec<String>,
    surname: String,
    net_pay_pence: i64,
}
