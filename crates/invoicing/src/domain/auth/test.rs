use super::*;

const TEAM: Uuid = Uuid::from_u128(1);

#[test]
fn only_admins_and_owners_hold_the_admin_role() {
    for (role, admin) in [
        (TeamRole::Member, false),
        (TeamRole::Admin, true),
        (TeamRole::Owner, true),
    ] {
        let receipt = InvoicingTeamReceipt::dangerously_for(TEAM, "macro|person@example.com", role);
        assert_eq!(receipt.is_admin(), admin, "{role:?}");
        assert_eq!(receipt.team_id(), TEAM);
        assert_eq!(
            receipt.member().map(|user| user.as_ref().to_owned()),
            Some("macro|person@example.com".to_owned())
        );
    }
}

#[test]
fn access_failures_map_to_what_the_caller_can_act_on() {
    assert!(matches!(
        access_error(AccessError::Unauthorized),
        InvoicingError::AccessDenied
    ));
    assert!(matches!(
        access_error(AccessError::NotFound("crm company")),
        InvoicingError::NotFound("company")
    ));
    assert!(matches!(
        access_error(AccessError::internal("database down")),
        InvoicingError::Internal(_)
    ));
}
