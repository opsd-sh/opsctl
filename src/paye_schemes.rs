//! Commands for PAYE schemes belonging to a business.

use clap::Subcommand;
use opsd::{
    OpsdClient,
    types::{
        AccountsOfficeReference, BusinessId, CreatePayeSchemeRequest, EmployerReference,
        EmploymentAllowance, PayeSchemeId, PayeSchemeName, RolloverPayeSchemeRequest,
    },
};

use std::path::PathBuf;

use crate::{
    hmrc_credentials::{HmrcCredentials, read_password},
    print_json,
};
use opsd::types::*;

#[derive(Debug, Subcommand)]
pub(crate) enum PayeSchemesCommand {
    /// List PAYE scheme summaries without HMRC references.
    List {
        /// Public ID of the business.
        business_id: BusinessId,
    },
    /// Get one scheme including its HMRC references and any saved UTR.
    Get {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
    },
    /// Create a PAYE scheme.
    Create {
        /// Public ID of the business.
        business_id: BusinessId,
        /// User-facing name of the PAYE scheme.
        #[arg(long)]
        name: PayeSchemeName,
        /// Employer type (company or sole_trader).
        #[arg(long)]
        employer_type: EmployerType,
        /// Optional Corporation Tax UTR (company) or Self Assessment UTR (sole trader).
        #[arg(long)]
        utr: Option<String>,
        /// Employer PAYE reference.
        #[arg(long)]
        employer_reference: EmployerReference,
        /// Accounts Office reference.
        #[arg(long)]
        accounts_office_reference: AccountsOfficeReference,
        /// Initial tax year, e.g. 2026 for 2026-27.
        #[arg(long)]
        tax_year_start: i32,
        #[arg(long)]
        employment_allowance: EmploymentAllowance,
    },
    /// Update selected scheme details using the reviewed rollover_generation.
    #[command(group(clap::ArgGroup::new("changes").required(true).multiple(true).args([
        "name", "employer_type", "employer_reference", "accounts_office_reference",
        "employment_allowance", "utr", "clear_utr"
    ])))]
    Update {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        #[arg(long)]
        expected_generation: u64,
        #[arg(long)]
        name: Option<PayeSchemeName>,
        /// Changing type requires explicitly replacing or clearing any existing UTR.
        #[arg(long)]
        employer_type: Option<EmployerType>,
        #[arg(long)]
        employer_reference: Option<EmployerReference>,
        #[arg(long)]
        accounts_office_reference: Option<AccountsOfficeReference>,
        #[arg(long)]
        employment_allowance: Option<EmploymentAllowance>,
        #[arg(long, conflicts_with = "clear_utr")]
        utr: Option<String>,
        #[arg(long)]
        clear_utr: bool,
    },
    /// Permanently delete an unused PAYE scheme using its reviewed rollover_generation.
    Delete {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        #[arg(long)]
        expected_generation: u64,
    },
    /// Request year rollover, including an end-of-year FPS and a new-year EPS.
    ///
    /// The EPS declares the supplied Employment Allowance decision. An
    /// explicit retry or resume command continues an interrupted rollover.
    Rollover {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        #[arg(long)]
        tax_year_start: i32,
        #[arg(long)]
        employment_allowance: EmploymentAllowance,
        #[arg(long)]
        expected_generation: u64,
        #[command(flatten)]
        credentials: HmrcCredentials,
    },
    /// List rollovers, including completed or cancelled operations.
    Rollovers {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
    },
    /// Read progress, versions and available actions.
    RolloverStatus {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        rollover_id: PayeSchemeRolloverId,
    },
    /// Read submission attempts and saved actions.
    RolloverHistory {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        rollover_id: PayeSchemeRolloverId,
    },
    /// Retry an eligible rollover submission.
    RetryRollover {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        rollover_id: PayeSchemeRolloverId,
        #[arg(long)]
        expected_version: u64,
        #[command(flatten)]
        credentials: HmrcCredentials,
    },
    /// Cancel the specified rollover when its available actions permit it.
    CancelRollover {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        rollover_id: PayeSchemeRolloverId,
        #[arg(long)]
        expected_version: u64,
    },
    /// Resume polling, reconciliation or EPS dispatch.
    ResumeRollover {
        business_id: BusinessId,
        paye_scheme_id: PayeSchemeId,
        rollover_id: PayeSchemeRolloverId,
        #[arg(long)]
        expected_version: u64,
        #[command(subcommand)]
        action: RolloverResumeArgs,
    },
}

/// Executes a PAYE scheme command against the authenticated public API.
pub(crate) async fn execute(
    client: &OpsdClient,
    command: PayeSchemesCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        PayeSchemesCommand::Update {
            business_id,
            paye_scheme_id,
            expected_generation,
            name,
            employer_type,
            employer_reference,
            accounts_office_reference,
            employment_allowance,
            utr,
            clear_utr,
        } => {
            let request = UpdatePayeSchemeRequest {
                expected_generation,
                name,
                employer_type,
                employer_reference,
                accounts_office_reference,
                employment_allowance,
                utr: if clear_utr {
                    FieldUpdate::Clear
                } else {
                    utr.map_or(FieldUpdate::Unchanged, FieldUpdate::Set)
                },
            };
            print_json(
                &client
                    .update_paye_scheme(business_id, paye_scheme_id, &request)
                    .await?,
            )?;
        }
        PayeSchemesCommand::Delete {
            business_id,
            paye_scheme_id,
            expected_generation,
        } => {
            client
                .delete_paye_scheme(business_id, paye_scheme_id, expected_generation)
                .await?;
        }
        PayeSchemesCommand::Rollovers {
            business_id,
            paye_scheme_id,
        } => print_json(
            &client
                .list_paye_scheme_rollovers(business_id, paye_scheme_id)
                .await?,
        )?,
        PayeSchemesCommand::RolloverStatus {
            business_id,
            paye_scheme_id,
            rollover_id,
        } => print_json(
            &client
                .get_paye_scheme_rollover(business_id, paye_scheme_id, rollover_id)
                .await?,
        )?,
        PayeSchemesCommand::RolloverHistory {
            business_id,
            paye_scheme_id,
            rollover_id,
        } => print_json(
            &client
                .get_paye_scheme_rollover_history(business_id, paye_scheme_id, rollover_id)
                .await?,
        )?,
        PayeSchemesCommand::RetryRollover {
            business_id,
            paye_scheme_id,
            rollover_id,
            expected_version,
            credentials,
        } => print_json(
            &client
                .retry_paye_scheme_rollover(
                    business_id,
                    paye_scheme_id,
                    rollover_id,
                    &RetryRolloverRequest {
                        expected_version,
                        sender_id: credentials.sender_id,
                        password: read_password(&credentials.password_file)?,
                    },
                )
                .await?,
        )?,
        PayeSchemesCommand::CancelRollover {
            business_id,
            paye_scheme_id,
            rollover_id,
            expected_version,
        } => print_json(
            &client
                .cancel_paye_scheme_rollover(
                    business_id,
                    paye_scheme_id,
                    rollover_id,
                    &VersionedActionRequest { expected_version },
                )
                .await?,
        )?,
        PayeSchemesCommand::ResumeRollover {
            business_id,
            paye_scheme_id,
            rollover_id,
            expected_version,
            action,
        } => {
            let request = match action {
                RolloverResumeArgs::Polling => ResumeRolloverRequest::Polling { expected_version },
                RolloverResumeArgs::Reconciliation { password_file } => {
                    ResumeRolloverRequest::Reconciliation {
                        expected_version,
                        password: read_password(&password_file)?,
                    }
                }
                RolloverResumeArgs::SendEps { credentials } => ResumeRolloverRequest::SendEps {
                    expected_version,
                    sender_id: credentials.sender_id,
                    password: read_password(&credentials.password_file)?,
                },
            };
            print_json(
                &client
                    .resume_paye_scheme_rollover(business_id, paye_scheme_id, rollover_id, &request)
                    .await?,
            )?;
        }
        PayeSchemesCommand::Get {
            business_id,
            paye_scheme_id,
        } => print_json(&client.get_paye_scheme(business_id, paye_scheme_id).await?)?,
        PayeSchemesCommand::List { business_id } => {
            print_json(&client.list_paye_schemes(business_id).await?)?
        }
        PayeSchemesCommand::Create {
            business_id,
            name,
            employer_type,
            utr,
            employer_reference,
            accounts_office_reference,
            tax_year_start,
            employment_allowance,
        } => print_json(
            &client
                .create_paye_scheme(
                    business_id,
                    &CreatePayeSchemeRequest {
                        name,
                        employer_type,
                        utr,
                        employer_reference,
                        accounts_office_reference,
                        tax_year_start,
                        employment_allowance,
                    },
                )
                .await?,
        )?,
        PayeSchemesCommand::Rollover {
            business_id,
            paye_scheme_id,
            tax_year_start,
            employment_allowance,
            expected_generation,
            credentials,
        } => {
            print_json(
                &client
                    .rollover_paye_scheme(
                        business_id,
                        paye_scheme_id,
                        &RolloverPayeSchemeRequest {
                            expected_generation,
                            sender_id: credentials.sender_id,
                            password: read_password(&credentials.password_file)?,
                            tax_year_start,
                            employment_allowance,
                        },
                    )
                    .await?,
            )?;
        }
    }

    Ok(())
}

#[derive(Debug, Subcommand)]
pub(crate) enum RolloverResumeArgs {
    Polling,
    Reconciliation {
        #[arg(long)]
        password_file: PathBuf,
    },
    SendEps {
        #[command(flatten)]
        credentials: HmrcCredentials,
    },
}
