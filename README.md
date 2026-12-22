# TURBO FASHIONS
Rust Cloudflare Worker backend, D1 inventory and sales database, R2 product image bucket, HTML/CSS/JavaScript storefront and private operations interface.

## Brand colours
Ink #18212F; sky blue #39A9E8; lime #A8E833; white #FFFFFF. The prohibited navy colour is not used.

## PWA
The root manifest installs the storefront shell. The service worker caches only same-origin static GET shell assets. API requests are never cached.

## Local build
Install Rust, wasm32-unknown-unknown, worker-build and Wrangler. Apply migrations from migrations/ and run the Worker locally.

## Manual deployment
Build and validate locally, apply the migration to the dedicated D1 database, configure required Worker secrets, then deploy manually. GitHub auto-deployment must remain disabled.

## Important status
The current commit establishes the schema, inventory ledger triggers, atomic sale backend foundation, storefront PWA and operations UI scaffold. Email/password enrollment, verification and recovery, complete dashboard/report/receipt endpoints, R2 upload, AI provider integration and end-to-end verification remain incomplete. Do not onboard staff or treat the application as production-ready until those paths are implemented and tested. Never commit secrets; this repository is public.
