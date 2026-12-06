-- Customer invoicing, step 1: team settings, tax rates, the product
-- catalogue, billing profiles on CRM companies, their sites and per-customer
-- prices (docs/design/customer-invoicing.md). Every table is new; the
-- foreign keys to team and crm_companies take short locks on those tables
-- until the file ends, so it holds only these statements.
--
-- Money is integer minor units (BIGINT), tax rates basis points, never
-- floats. Rows carry team_id, and references between invoicing tables
-- include it, so a row can't name another team's row.
--
-- Cleanup: deleting a team removes all of it. A billing profile keeps its CRM
-- company from being deleted (no ON DELETE action): CRM mailbox removal skips
-- companies with one and a merge moves it to the company that stays.
SET LOCAL lock_timeout = '5s';

CREATE TABLE invoicing_tax_rates (
    id                UUID        PRIMARY KEY,
    team_id           UUID        NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    name              TEXT        NOT NULL CHECK (btrim(name) <> ''),
    rate_basis_points INTEGER     NOT NULL CHECK (rate_basis_points BETWEEN 0 AND 10000),
    xero_tax_type     TEXT,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (team_id, id)
);

-- Serves the team's list (ordered by name) and keeps names unique per team.
CREATE UNIQUE INDEX invoicing_tax_rates_team_name_idx
    ON invoicing_tax_rates (team_id, lower(name));

CREATE TABLE team_invoicing_settings (
    team_id                 UUID        PRIMARY KEY REFERENCES team (id) ON DELETE CASCADE,
    enabled                 BOOLEAN     NOT NULL DEFAULT false,
    currency                TEXT        CHECK (currency ~ '^[A-Z]{3}$'),
    time_zone               TEXT,
    default_tax_rate_id     UUID,
    number_prefix           TEXT        NOT NULL DEFAULT 'INV-',
    next_number             BIGINT      NOT NULL DEFAULT 1 CHECK (next_number > 0),
    due_day                 SMALLINT    NOT NULL DEFAULT 20 CHECK (due_day BETWEEN 1 AND 28),
    sender_name             TEXT,
    reply_to                TEXT,
    template_intro          TEXT,
    template_footer         TEXT,
    payment_details         TEXT,
    xero_holder_user_id     TEXT,
    xero_tenant_id          TEXT,
    xero_sales_account_code TEXT,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- A rate in use as the default can't be deleted.
    FOREIGN KEY (team_id, default_tax_rate_id) REFERENCES invoicing_tax_rates (team_id, id)
);

CREATE TABLE invoicing_products (
    id                      UUID        PRIMARY KEY,
    team_id                 UUID        NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    kind                    TEXT        NOT NULL CHECK (kind IN ('service', 'physical', 'labour')),
    sku                     TEXT        CHECK (btrim(sku) <> ''),
    name                    TEXT        NOT NULL CHECK (btrim(name) <> ''),
    unit                    TEXT,
    default_price_minor     BIGINT      NOT NULL,
    cost_minor              BIGINT,
    -- NULL: the team's default rate.
    tax_rate_id             UUID,
    default_interval_months SMALLINT    CHECK (default_interval_months IN (1, 3, 12)),
    default_bill_in_advance BOOLEAN     NOT NULL DEFAULT false,
    stock_tracked           BOOLEAN     NOT NULL DEFAULT false,
    serialised              BOOLEAN     NOT NULL DEFAULT false CHECK (NOT serialised OR stock_tracked),
    xero_account_code       TEXT,
    xero_item_code          TEXT,
    archived_at             TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (team_id, id),
    -- A rate in use by a product can't be deleted.
    FOREIGN KEY (team_id, tax_rate_id) REFERENCES invoicing_tax_rates (team_id, id)
);

-- The catalogue's keyset page: one team, by name, id as the tiebreak.
CREATE INDEX invoicing_products_team_name_idx
    ON invoicing_products (team_id, lower(name), id);

CREATE UNIQUE INDEX invoicing_products_team_sku_idx
    ON invoicing_products (team_id, lower(sku)) WHERE sku IS NOT NULL;

CREATE INDEX invoicing_products_tax_rate_idx
    ON invoicing_products (tax_rate_id) WHERE tax_rate_id IS NOT NULL;

CREATE TABLE invoicing_customers (
    id               UUID        PRIMARY KEY,
    team_id          UUID        NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    -- One billing profile per CRM company. No ON DELETE action: a company
    -- with a billing profile can't be deleted.
    company_id       UUID        NOT NULL UNIQUE REFERENCES crm_companies (id),
    billing_email_to TEXT[]      NOT NULL DEFAULT '{}',
    billing_email_cc TEXT[]      NOT NULL DEFAULT '{}',
    billing_address  TEXT,
    tax_number       TEXT,
    -- NULL: the team's due day.
    due_day          SMALLINT    CHECK (due_day BETWEEN 1 AND 28),
    invoice_per_site BOOLEAN     NOT NULL DEFAULT false,
    status           TEXT        NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive')),
    xero_contact_id  TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (team_id, id)
);

-- The team's customers, newest first.
CREATE INDEX invoicing_customers_team_created_idx
    ON invoicing_customers (team_id, created_at DESC, id DESC);

CREATE TABLE invoicing_customer_sites (
    id               UUID        PRIMARY KEY,
    team_id          UUID        NOT NULL,
    customer_id      UUID        NOT NULL,
    name             TEXT        NOT NULL CHECK (btrim(name) <> ''),
    address          TEXT,
    -- NULL: the customer's billing emails.
    billing_email_to TEXT[],
    billing_email_cc TEXT[],
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (team_id, id),
    FOREIGN KEY (team_id, customer_id)
        REFERENCES invoicing_customers (team_id, id) ON DELETE CASCADE
);

-- A customer's sites by name, unique per customer.
CREATE UNIQUE INDEX invoicing_customer_sites_customer_name_idx
    ON invoicing_customer_sites (customer_id, lower(name));

CREATE TABLE invoicing_customer_prices (
    team_id     UUID        NOT NULL,
    customer_id UUID        NOT NULL,
    product_id  UUID        NOT NULL,
    price_minor BIGINT      NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, product_id),
    FOREIGN KEY (team_id, customer_id)
        REFERENCES invoicing_customers (team_id, id) ON DELETE CASCADE,
    -- A deleted product takes its customer prices with it; later steps keep
    -- products that are on invoices (archive instead).
    FOREIGN KEY (team_id, product_id)
        REFERENCES invoicing_products (team_id, id) ON DELETE CASCADE
);

-- Deleting a product finds its customer prices.
CREATE INDEX invoicing_customer_prices_product_idx
    ON invoicing_customer_prices (product_id);
