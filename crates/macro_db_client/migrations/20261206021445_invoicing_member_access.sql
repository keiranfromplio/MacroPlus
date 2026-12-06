-- Per-member access to the team's invoicing (the Billing section), beside
-- crm_access. Off until an admin turns it on; admins and owners always have
-- it. A constant default adds the column without rewriting team_user.
SET LOCAL lock_timeout = '5s';

ALTER TABLE team_user ADD COLUMN invoicing_access boolean NOT NULL DEFAULT false;
