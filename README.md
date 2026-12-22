# TURBO FASHIONS
Rust Cloudflare Worker backend, D1 inventory and sales database, R2 product image bucket, HTML/CSS/JavaScript storefront and private operations interface.

## Brand colours
Ink #202830; sky blue #39A9E8; lime #A8E833; white #FFFFFF. The prohibited navy colour is not used.

## PWA
The root manifest installs the storefront shell. The service worker caches only same-origin static GET shell assets. API requests are never cached.

## Local build
Install Rust, wasm32-unknown-unknown, worker-build and Wrangler. Apply migrations from migrations/ and run the Worker locally.

## Manual deployment
Build and validate locally, apply the migration to the dedicated D1 database, configure required Worker secrets, then deploy manually. GitHub auto-deployment must remain disabled.

## Important status
The current commit establishes the schema, inventory ledger triggers, atomic sale backend foundation, storefront PWA and operations UI scaffold. Email/password enrollment, verification and recovery, complete dashboard/report/receipt endpoints, R2 upload, AI provider integration and end-to-end verification remain incomplete. Do not onboard staff or treat the application as production-ready until those paths are implemented and tested. Never commit secrets; this repository is public.

## Required Worker configuration before authentication can be used
Configure these values in Cloudflare Worker settings (never commit them):
- Secret `BOOTSTRAP_TOKEN` (at least 32 characters, used once to create the first administrator)
- Secret `RESEND_API_KEY`
- Variable `EMAIL_FROM` (verified sender address in the email provider)
- Variable `PUBLIC_BASE_URL` (the deployed origin, with no trailing slash)
- Secret `GOOGLE_CLIENT_ID` (Google OAuth 2.0 Web application client ID)
- Secret `GOOGLE_CLIENT_SECRET` (matching OAuth client secret)

For Google sign-in, register the exact authorized redirect URI `https://turbofashions.pages.dev/api/auth/google/callback` in Google Cloud Console (or use the production custom domain if the site is moved there). Add the two Google OAuth secrets to the Cloudflare Worker. Google sign-in matches a verified Google email to an existing active, verified TURBO FASHIONS user; it does not auto-create staff accounts or grant access to unregistered addresses.

Use `/app/setup.html` once to create the first administrator. The account remains pending until the verification email is used. Admin-created staff accounts also require email verification. Password recovery uses one-time 24-hour tokens. The initial setup page is public, but the bootstrap secret is required and bootstrap is permanently closed once the first user exists.

## AI configuration
The assistant sends only fixed, permission-appropriate D1 query results to the configured model. It never receives database access or credentials. Set Worker variables `AI_PROVIDER=workers_ai`, `CF_ACCOUNT_ID`, `AI_MODEL`, and optionally `AI_GATEWAY_ID=default`; set secret `AI_API_KEY` to a Cloudflare API token authorized for Workers AI. For an OpenAI-compatible alternative, set `AI_PROVIDER` to a non-Workers-AI provider, `AI_PROVIDER_URL` to its chat-completions endpoint, `AI_MODEL` to its model name, and `AI_API_KEY` to its server-side key. The provider key is never sent to the browser.

## Store receipt identity
Set Worker variables `STORE_NAME` (defaults to TURBO FASHIONS), `STORE_ADDRESS`, `STORE_PHONE` and `STORE_EMAIL` to print the store's actual details on customer receipts. Do not invent or display unverified business contact details.
