# Security Policy

## Supported versions

Fixes land on the default branch only. Older commits, forks, and copies are unsupported.

## Reporting

Do not report vulnerabilities in public issues, discussions, or pull requests. Use the repository **Security → Report a vulnerability** form. Please include the affected files or components, the commit SHA tested, reproduction steps, and the impact.

## Scope

In scope: `app/`, `crates/`, and build configuration.

Out of scope: vulnerabilities in third-party dependencies (report upstream; if one affects KEMXTRI, report it here too), physical or social attacks, denial-of-service, and scanner findings without demonstrated impact.

## Response

| Step | Target |
| ---- | ------ |
| Acknowledge | Within 5 business days |
| Assessment | Within 10 business days |
| Updates | At least every 14 days until resolved |

We practice coordinated disclosure — please allow time to fix before publishing. With your permission, you will be credited in the advisory.

Test only against your own local instance and data. Never commit secrets or credentials.
