-- Customer invoicing, step 2: recurring services, draft invoices with their
-- lines, and the audit trail (docs/design/customer-invoicing.md). Every table
-- is new; the foreign keys to team and the step 1 invoicing tables take short
-- locks on those until the file ends, so it holds only these statements.
--
-- Money is integer minor units (BIGINT), quantities NUMERIC(12,3), tax basis
-- points. Rows carry team_id and references between invoicing tables include
-- it. Production runs PostgreSQL 14: no NULLS NOT DISTINCT and no column list
-- on ON DELETE SET NULL, so "no site" is folded with COALESCE where it is part
-- of a key, and references that must survive their target have no action.
--
-- Keeping history: a product on a line or a recurring service can only be
-- archived, a billing profile with invoices, a site on a line or a service,
-- and a recurring service on a line can't be deleted (no ON DELETE action).
-- Deleting a draft invoice takes its lines with it; its events stay.
SET LOCAL lock_timeout = '5s';

CREATE TABLE invoicing_recurring_services (
    id                   UUID          PRIMARY KEY,
    team_id              UUID          NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    customer_id          UUID          NOT NULL,
    -- For a customer billed per site, the site's invoice; otherwise a label.
    site_id              UUID,
    product_id           UUID          NOT NULL,
    -- NULL: the product's name.
    description          TEXT          CHECK (btrim(description) <> ''),
    quantity             NUMERIC(12,3) NOT NULL CHECK (quantity > 0),
    -- NULL: the customer's own price, then the product's default.
    price_override_minor BIGINT,
    interval_months      SMALLINT      NOT NULL CHECK (interval_months IN (1, 3, 12)),
    bill_in_advance      BOOLEAN       NOT NULL DEFAULT false,
    start_date           DATE          NOT NULL,
    -- The last day of service; its period is billed, later ones are not.
    end_date             DATE          CHECK (end_date >= start_date),
    status               TEXT          NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused')),
    created_at           TIMESTAMPTZ   NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ   NOT NULL DEFAULT now(),
    UNIQUE (team_id, id),
    -- A customer without invoices takes its services with it.
    FOREIGN KEY (team_id, customer_id)
        REFERENCES invoicing_customers (team_id, id) ON DELETE CASCADE,
    FOREIGN KEY (team_id, site_id) REFERENCES invoicing_customer_sites (team_id, id),
    FOREIGN KEY (team_id, product_id) REFERENCES invoicing_products (team_id, id)
);

-- A customer's services, and the drafting job's "customers with services".
CREATE INDEX invoicing_recurring_services_customer_idx
    ON invoicing_recurring_services (team_id, customer_id, created_at, id);

-- Deleting a product or site checks for services naming it.
CREATE INDEX invoicing_recurring_services_product_idx
    ON invoicing_recurring_services (product_id);
CREATE INDEX invoicing_recurring_services_site_idx
    ON invoicing_recurring_services (site_id) WHERE site_id IS NOT NULL;

CREATE TABLE invoicing_invoices (
    id             UUID        PRIMARY KEY,
    team_id        UUID        NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    -- No ON DELETE action: a billing profile with invoices can't be deleted.
    customer_id    UUID        NOT NULL,
    -- Set only for a customer billed per site.
    site_id        UUID,
    -- Later steps move a draft on; only drafts exist until then.
    status         TEXT        NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'approved', 'sent', 'part_paid', 'paid', 'void')),
    -- Made by a person with any date, outside the monthly drafting.
    one_off        BOOLEAN     NOT NULL DEFAULT false,
    issue_date     DATE        NOT NULL,
    due_date       DATE        NOT NULL CHECK (due_date >= issue_date),
    currency       TEXT        NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    -- Kept equal to the sum of the lines by every change; frozen at approval.
    subtotal_minor BIGINT      NOT NULL DEFAULT 0,
    tax_minor      BIGINT      NOT NULL DEFAULT 0,
    total_minor    BIGINT      NOT NULL DEFAULT 0,
    -- Optimistic concurrency: every change names the version it read.
    row_version    BIGINT      NOT NULL DEFAULT 1 CHECK (row_version > 0),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (team_id, id),
    FOREIGN KEY (team_id, customer_id) REFERENCES invoicing_customers (team_id, id),
    FOREIGN KEY (team_id, site_id) REFERENCES invoicing_customer_sites (team_id, id)
);

-- One open monthly draft per customer, site (or none) and issue date, so two
-- drafting runs, or a run racing a person, make one draft.
CREATE UNIQUE INDEX invoicing_invoices_open_draft_idx
    ON invoicing_invoices (
        customer_id,
        COALESCE(site_id, '00000000-0000-0000-0000-000000000000'::uuid),
        issue_date
    )
    WHERE status = 'draft' AND NOT one_off;

-- The team's invoices newest first, by status, and one customer's.
CREATE INDEX invoicing_invoices_team_issue_idx
    ON invoicing_invoices (team_id, issue_date DESC, id DESC);
CREATE INDEX invoicing_invoices_team_status_issue_idx
    ON invoicing_invoices (team_id, status, issue_date DESC, id DESC);
CREATE INDEX invoicing_invoices_customer_issue_idx
    ON invoicing_invoices (customer_id, issue_date DESC, id DESC);
CREATE INDEX invoicing_invoices_site_idx
    ON invoicing_invoices (site_id) WHERE site_id IS NOT NULL;

CREATE TABLE invoicing_invoice_lines (
    id                   UUID          PRIMARY KEY,
    team_id              UUID          NOT NULL,
    invoice_id           UUID          NOT NULL,
    position             INTEGER       NOT NULL,
    kind                 TEXT          NOT NULL
        CHECK (kind IN ('recurring', 'product', 'labour', 'text')),
    -- A label on a combined invoice; the invoice's site on a per-site one.
    site_id              UUID,
    recurring_service_id UUID,
    -- The billed period, first and last day.
    period_start         DATE,
    period_end           DATE          CHECK (period_end >= period_start),
    product_id           UUID,
    description          TEXT          NOT NULL CHECK (btrim(description) <> ''),
    quantity             NUMERIC(12,3),
    unit_price_minor     BIGINT,
    tax_rate_id          UUID,
    tax_basis_points     INTEGER       CHECK (tax_basis_points BETWEEN 0 AND 10000),
    -- A recurring line a person changed no longer follows its service.
    hand_edited          BOOLEAN       NOT NULL DEFAULT false,
    -- Labour from tasks, a later step; no behaviour yet.
    task_id              UUID,
    created_at           TIMESTAMPTZ   NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ   NOT NULL DEFAULT now(),
    CHECK ((kind = 'recurring') = (recurring_service_id IS NOT NULL)),
    CHECK (kind <> 'recurring' OR (period_start IS NOT NULL AND period_end IS NOT NULL)),
    CHECK (kind <> 'product' OR product_id IS NOT NULL),
    CHECK ((kind = 'text') = (quantity IS NULL AND unit_price_minor IS NULL)),
    CHECK (kind <> 'text' OR (quantity IS NULL) = (unit_price_minor IS NULL)),
    FOREIGN KEY (team_id, invoice_id)
        REFERENCES invoicing_invoices (team_id, id) ON DELETE CASCADE,
    FOREIGN KEY (team_id, site_id) REFERENCES invoicing_customer_sites (team_id, id),
    FOREIGN KEY (team_id, recurring_service_id)
        REFERENCES invoicing_recurring_services (team_id, id),
    -- A product on a line can be archived, not deleted.
    FOREIGN KEY (team_id, product_id) REFERENCES invoicing_products (team_id, id),
    FOREIGN KEY (team_id, tax_rate_id) REFERENCES invoicing_tax_rates (team_id, id)
);

-- One line per service and period across all invoices, so drafting is safe
-- to repeat and a run racing a person adds one line.
CREATE UNIQUE INDEX invoicing_invoice_lines_service_period_idx
    ON invoicing_invoice_lines (recurring_service_id, period_start)
    WHERE recurring_service_id IS NOT NULL;

-- An invoice's lines in order.
CREATE INDEX invoicing_invoice_lines_invoice_idx
    ON invoicing_invoice_lines (invoice_id, position, id);

-- Deleting a product, site or tax rate checks for lines naming it.
CREATE INDEX invoicing_invoice_lines_product_idx
    ON invoicing_invoice_lines (product_id) WHERE product_id IS NOT NULL;
CREATE INDEX invoicing_invoice_lines_site_idx
    ON invoicing_invoice_lines (site_id) WHERE site_id IS NOT NULL;
CREATE INDEX invoicing_invoice_lines_tax_rate_idx
    ON invoicing_invoice_lines (tax_rate_id) WHERE tax_rate_id IS NOT NULL;

-- Who drafted and changed each invoice, and later who approved, sent and
-- voided it. No reference to the invoice, so a deleted draft keeps its trail.
CREATE TABLE invoicing_events (
    id            UUID        PRIMARY KEY,
    team_id       UUID        NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    invoice_id    UUID        NOT NULL,
    customer_id   UUID        NOT NULL,
    -- NULL: the drafting job.
    actor_user_id TEXT,
    kind          TEXT        NOT NULL CHECK (btrim(kind) <> ''),
    line_id       UUID,
    -- The invoice's version after the change.
    row_version   BIGINT      NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- An invoice's trail, newest first.
CREATE INDEX invoicing_events_invoice_idx
    ON invoicing_events (invoice_id, created_at DESC, id DESC);
