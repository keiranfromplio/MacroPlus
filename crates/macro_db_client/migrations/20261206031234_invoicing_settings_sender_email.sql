-- The address a team's invoice emails are sent from, beside sender_name.
-- Nullable with no default: adding it changes only the catalog.
SET LOCAL lock_timeout = '5s';

ALTER TABLE team_invoicing_settings ADD COLUMN sender_email TEXT;
