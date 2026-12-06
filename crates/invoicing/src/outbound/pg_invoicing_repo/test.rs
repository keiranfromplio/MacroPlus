use chrono::Utc;
use macro_db_migrator::MACRO_DB_MIGRATIONS;
use sqlx::PgPool;
use uuid::Uuid;

use super::PgInvoicingRepository;
use crate::domain::{
    models::{
        CustomerPrice, CustomerQuery, InvoicingError, NewCustomer, NewCustomerSite, NewProduct,
        NewTaxRate, ProductKind, ProductQuery, SettingsPatch, SitePatch,
    },
    ports::InvoicingRepository,
};

mod invoices;

const ADMIN: &str = "macro|invoicing-admin@example.com";
const MEMBER: &str = "macro|invoicing-member@example.com";
const OTHER_OWNER: &str = "macro|invoicing-other@example.com";

async fn seed_user(pool: &PgPool, user: &str) {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO macro_user (id, username, email, stripe_customer_id) VALUES ($1,$2,$2,$2)",
        id,
        user
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        r#"INSERT INTO "User" (id, email, macro_user_id) VALUES ($1,$1,$2)"#,
        user,
        id
    )
    .execute(pool)
    .await
    .unwrap();
}

/// A team owned by `owner`. A person belongs to one team.
async fn seed_team(pool: &PgPool, name: &str, owner: &str) -> Uuid {
    let team = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO team (id, name, owner_id) VALUES ($1, $2, $3)",
        team,
        name,
        owner
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'owner')",
        owner,
        team
    )
    .execute(pool)
    .await
    .unwrap();
    team
}

async fn seed_company(pool: &PgPool, team: Uuid) -> Uuid {
    let company = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO crm_companies (id, team_id, custom_name, first_interaction, last_interaction)
         VALUES ($1, $2, 'Company', now(), now())",
        company,
        team
    )
    .execute(pool)
    .await
    .unwrap();
    company
}

async fn setup(pool: &PgPool) -> (PgInvoicingRepository, Uuid, Uuid) {
    seed_user(pool, ADMIN).await;
    seed_user(pool, MEMBER).await;
    seed_user(pool, OTHER_OWNER).await;
    let team = seed_team(pool, "One", ADMIN).await;
    let other = seed_team(pool, "Two", OTHER_OWNER).await;
    sqlx::query!(
        "INSERT INTO team_user (user_id, team_id, team_role) VALUES ($1, $2, 'member')",
        MEMBER,
        team
    )
    .execute(pool)
    .await
    .unwrap();
    (PgInvoicingRepository::new(pool.clone()), team, other)
}

fn product(name: &str, sku: Option<&str>) -> NewProduct {
    NewProduct {
        kind: ProductKind::Service,
        sku: sku.map(str::to_owned),
        name: name.to_owned(),
        unit: None,
        default_price_minor: 1000,
        cost_minor: None,
        tax_rate_id: None,
        default_interval_months: Some(1),
        default_bill_in_advance: true,
        stock_tracked: false,
        serialised: false,
        xero_account_code: None,
        xero_item_code: None,
    }
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn member_access_lets_admins_in_and_members_by_switch(pool: PgPool) {
    let (repo, team, other) = setup(&pool).await;
    assert!(repo.member_has_access(team, ADMIN).await.unwrap());
    assert!(!repo.member_has_access(team, MEMBER).await.unwrap());

    // crates/teams writes the switch.
    sqlx::query!(
        "UPDATE team_user SET invoicing_access = true WHERE team_id = $1 AND user_id = $2",
        team,
        MEMBER,
    )
    .execute(&pool)
    .await
    .unwrap();
    let changed = repo.member(team, MEMBER).await.unwrap().unwrap();
    assert!(changed.invoicing_access && !changed.is_admin);
    assert!(repo.member(team, ADMIN).await.unwrap().unwrap().is_admin);
    assert!(repo.member_has_access(team, MEMBER).await.unwrap());
    // The switch is per team.
    assert!(!repo.member_has_access(other, MEMBER).await.unwrap());
    assert!(
        repo.member(team, "macro|nobody@example.com")
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(repo.member_access(team).await.unwrap().len(), 2);
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn settings_are_created_on_first_save_and_reject_another_teams_rate(pool: PgPool) {
    let (repo, team, other) = setup(&pool).await;
    assert!(repo.settings(team).await.unwrap().is_none());

    let foreign = repo
        .insert_tax_rate(
            NewTaxRate {
                name: "GST".into(),
                rate_basis_points: 1500,
                xero_tax_type: None,
            }
            .into_tax_rate(other, Utc::now())
            .unwrap(),
        )
        .await
        .unwrap();
    let saved = repo
        .update_settings(team, |settings| {
            settings.apply(SettingsPatch {
                currency: Some(Some("NZD".into())),
                time_zone: Some(Some("Pacific/Auckland".into())),
                enabled: Some(true),
                sender_email: Some(Some("Billing@Example.com".into())),
                ..SettingsPatch::default()
            })
        })
        .await
        .unwrap();
    assert!(saved.enabled);
    assert_eq!(saved.sender_email.as_deref(), Some("billing@example.com"));
    assert_eq!(repo.settings(team).await.unwrap().unwrap(), saved);

    let refused = repo
        .update_settings(team, |mut settings| {
            settings.default_tax_rate_id = Some(foreign.id);
            Ok(settings)
        })
        .await;
    assert!(matches!(refused, Err(InvoicingError::NotFound("tax rate"))));
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn tax_rates_are_unique_per_team_and_refuse_deletion_in_use(pool: PgPool) {
    let (repo, team, other) = setup(&pool).await;
    let new = || NewTaxRate {
        name: "GST".into(),
        rate_basis_points: 1500,
        xero_tax_type: None,
    };
    let rate = repo
        .insert_tax_rate(new().into_tax_rate(team, Utc::now()).unwrap())
        .await
        .unwrap();
    let duplicate = repo
        .insert_tax_rate(
            NewTaxRate {
                name: "gst".into(),
                ..new()
            }
            .into_tax_rate(team, Utc::now())
            .unwrap(),
        )
        .await;
    assert!(matches!(duplicate, Err(InvoicingError::Conflict(_))));
    // Another team may use the same name.
    repo.insert_tax_rate(new().into_tax_rate(other, Utc::now()).unwrap())
        .await
        .unwrap();
    assert!(repo.tax_rate(other, rate.id).await.unwrap().is_none());

    let mut taxed = product("Support", None);
    taxed.tax_rate_id = Some(rate.id);
    repo.insert_product(taxed.into_product(team, Utc::now()).unwrap())
        .await
        .unwrap();
    assert!(matches!(
        repo.delete_tax_rate(team, rate.id).await,
        Err(InvoicingError::Conflict(_))
    ));
    assert!(matches!(
        repo.delete_tax_rate(other, rate.id).await,
        Err(InvoicingError::NotFound(_))
    ));
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn products_page_by_name_search_and_hide_archived(pool: PgPool) {
    let (repo, team, other) = setup(&pool).await;
    for (name, sku) in [
        ("alpha", Some("A-1")),
        ("Bravo", Some("B-1")),
        ("charlie", None),
        ("Delta", Some("D-1")),
    ] {
        repo.insert_product(product(name, sku).into_product(team, Utc::now()).unwrap())
            .await
            .unwrap();
    }
    repo.insert_product(
        product("alpha", None)
            .into_product(other, Utc::now())
            .unwrap(),
    )
    .await
    .unwrap();
    let duplicate_sku = repo
        .insert_product(
            product("Echo", Some("a-1"))
                .into_product(team, Utc::now())
                .unwrap(),
        )
        .await;
    assert!(matches!(duplicate_sku, Err(InvoicingError::Conflict(_))));

    let mut query = ProductQuery {
        search: None,
        include_archived: false,
        after: None,
        limit: 3,
    };
    let first = repo.products(team, &query).await.unwrap();
    let names: Vec<_> = first.products.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["alpha", "Bravo", "charlie"]);
    query.after = first.next;
    let second = repo.products(team, &query).await.unwrap();
    assert_eq!(second.products.len(), 1);
    assert_eq!(second.products[0].name, "Delta");
    assert!(second.next.is_none());

    let bravo = first.products[1].clone();
    repo.update_product(team, bravo.id, |mut p| {
        p.archived_at = Some(Utc::now());
        Ok(p)
    })
    .await
    .unwrap();
    let search = ProductQuery {
        search: Some("%b".into()),
        include_archived: false,
        after: None,
        limit: 10,
    };
    // `%` is matched literally, not as a wildcard.
    assert!(
        repo.products(team, &search)
            .await
            .unwrap()
            .products
            .is_empty()
    );
    let search = ProductQuery {
        search: Some("b-".into()),
        ..search
    };
    assert!(
        repo.products(team, &search)
            .await
            .unwrap()
            .products
            .is_empty()
    );
    let search = ProductQuery {
        include_archived: true,
        ..search
    };
    assert_eq!(
        repo.products(team, &search).await.unwrap().products.len(),
        1
    );
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn one_billing_profile_per_company_and_it_blocks_deleting_the_company(pool: PgPool) {
    let (repo, team, _) = setup(&pool).await;
    let company = seed_company(&pool, team).await;
    let customer = repo
        .insert_customer(
            NewCustomer {
                billing_email_to: vec!["Accounts@Example.com".into()],
                ..NewCustomer::default()
            }
            .into_customer(team, company, Utc::now())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(customer.billing_email_to, ["accounts@example.com"]);
    let second = repo
        .insert_customer(
            NewCustomer::default()
                .into_customer(team, company, Utc::now())
                .unwrap(),
        )
        .await;
    assert!(matches!(second, Err(InvoicingError::Conflict(_))));
    assert_eq!(
        repo.customer_for_company(team, company).await.unwrap(),
        Some(customer.clone())
    );

    let deleted = sqlx::query!("DELETE FROM crm_companies WHERE id = $1", company)
        .execute(&pool)
        .await;
    assert!(deleted.is_err(), "a billed company must not be deleted");

    let missing = repo
        .insert_customer(
            NewCustomer::default()
                .into_customer(team, Uuid::now_v7(), Utc::now())
                .unwrap(),
        )
        .await;
    assert!(matches!(missing, Err(InvoicingError::NotFound("company"))));
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn customers_page_newest_first(pool: PgPool) {
    let (repo, team, _) = setup(&pool).await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        let company = seed_company(&pool, team).await;
        let customer = repo
            .insert_customer(
                NewCustomer::default()
                    .into_customer(team, company, Utc::now())
                    .unwrap(),
            )
            .await
            .unwrap();
        ids.push(customer.id);
    }
    let mut query = CustomerQuery {
        status: None,
        after: None,
        limit: 2,
        search: None,
        company_ids: None,
    };
    let first = repo.customers(team, &query).await.unwrap();
    assert_eq!(
        first.customers.iter().map(|c| c.id).collect::<Vec<_>>(),
        [ids[2], ids[1]]
    );
    query.after = first.next;
    let second = repo.customers(team, &query).await.unwrap();
    assert_eq!(
        second.customers.iter().map(|c| c.id).collect::<Vec<_>>(),
        [ids[0]]
    );
    assert!(second.next.is_none());
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn customers_narrow_to_the_companies_a_search_matched(pool: PgPool) {
    let (repo, team, other) = setup(&pool).await;
    let mut companies = Vec::new();
    for _ in 0..3 {
        let company = seed_company(&pool, team).await;
        repo.insert_customer(
            NewCustomer::default()
                .into_customer(team, company, Utc::now())
                .unwrap(),
        )
        .await
        .unwrap();
        companies.push(company);
    }
    let elsewhere = seed_company(&pool, other).await;
    repo.insert_customer(
        NewCustomer::default()
            .into_customer(other, elsewhere, Utc::now())
            .unwrap(),
    )
    .await
    .unwrap();

    assert_eq!(
        repo.customer_company_ids(team, None, 2).await.unwrap(),
        [companies[2], companies[1]]
    );
    let page = repo
        .customers(
            team,
            &CustomerQuery {
                status: None,
                after: None,
                limit: 50,
                search: None,
                company_ids: Some(vec![companies[0], elsewhere]),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        page.customers
            .iter()
            .map(|customer| customer.company_id)
            .collect::<Vec<_>>(),
        [companies[0]]
    );
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn sites_and_prices_stay_in_their_team(pool: PgPool) {
    let (repo, team, other) = setup(&pool).await;
    let company = seed_company(&pool, team).await;
    let customer = repo
        .insert_customer(
            NewCustomer::default()
                .into_customer(team, company, Utc::now())
                .unwrap(),
        )
        .await
        .unwrap();
    let site = repo
        .insert_site(
            NewCustomerSite {
                name: "Head office".into(),
                ..NewCustomerSite::default()
            }
            .into_site(team, customer.id, Utc::now())
            .unwrap(),
        )
        .await
        .unwrap();
    let duplicate = repo
        .insert_site(
            NewCustomerSite {
                name: "head office".into(),
                ..NewCustomerSite::default()
            }
            .into_site(team, customer.id, Utc::now())
            .unwrap(),
        )
        .await;
    assert!(matches!(duplicate, Err(InvoicingError::Conflict(_))));
    let renamed = repo
        .update_site(team, site.id, |site| {
            site.apply(SitePatch {
                name: Some("Depot".into()),
                ..SitePatch::default()
            })
        })
        .await
        .unwrap();
    assert_eq!(renamed.name, "Depot");
    assert!(matches!(
        repo.delete_site(other, site.id).await,
        Err(InvoicingError::NotFound(_))
    ));

    let own = repo
        .insert_product(
            product("Support", None)
                .into_product(team, Utc::now())
                .unwrap(),
        )
        .await
        .unwrap();
    let foreign = repo
        .insert_product(
            product("Support", None)
                .into_product(other, Utc::now())
                .unwrap(),
        )
        .await
        .unwrap();
    let price = |product_id, price_minor| CustomerPrice {
        team_id: team,
        customer_id: customer.id,
        product_id,
        price_minor,
        updated_at: Utc::now(),
    };
    repo.set_customer_price(price(own.id, 800)).await.unwrap();
    let replaced = repo.set_customer_price(price(own.id, 700)).await.unwrap();
    assert_eq!(replaced.price_minor, 700);
    assert!(matches!(
        repo.set_customer_price(price(foreign.id, 1)).await,
        Err(InvoicingError::NotFound(_))
    ));
    assert_eq!(
        repo.customer_prices(team, customer.id, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        repo.remove_customer_price(team, customer.id, own.id)
            .await
            .unwrap()
    );
    assert!(
        !repo
            .remove_customer_price(team, customer.id, own.id)
            .await
            .unwrap()
    );

    // Deleting the profile takes its sites and prices, and only in its team.
    repo.set_customer_price(price(own.id, 800)).await.unwrap();
    assert!(matches!(
        repo.delete_customer(other, customer.id).await,
        Err(InvoicingError::NotFound("customer"))
    ));
    repo.delete_customer(team, customer.id).await.unwrap();
    assert!(repo.customer(team, customer.id).await.unwrap().is_none());
    let left = sqlx::query_scalar!(
        r#"SELECT (SELECT count(*) FROM invoicing_customer_sites WHERE customer_id = $1)
                + (SELECT count(*) FROM invoicing_customer_prices WHERE customer_id = $1)
           AS "left!""#,
        customer.id,
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
    assert!(matches!(
        repo.delete_customer(team, customer.id).await,
        Err(InvoicingError::NotFound("customer"))
    ));
}
