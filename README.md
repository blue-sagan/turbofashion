# Turbo Fashions

Responsive fashion storefront landing page built with semantic HTML, CSS and vanilla JavaScript.

## Brand palette
- Navy: #101D38
- Sky blue: #39A9E8
- Lime green: #A8E833
- White: #FFFFFF

## Preview locally
Open `index.html` in a browser, or run a static server from the repository root:

```bash
python -m http.server 8000
```

Then visit http://localhost:8000.

## Manual Cloudflare Pages deployment
This is a static site; no build command is required.

1. In Cloudflare, open Workers & Pages and create a Pages project using Direct Upload.
2. Upload the contents of this repository, with `index.html` at the project root.
3. Add the client's domain after confirming domain ownership and DNS access.

## Current scope
- Responsive landing page, collections, featured product cards and mobile navigation.
- Product category filters work.
- Demo shopping bag persists in the visitor's browser.
- No live checkout, inventory, order management, shipping, contact channel or newsletter provider is connected yet. The cart is a front-end demonstration only; connect the client's chosen commerce and payment services before accepting orders.

## Smoke tests
With Node.js 18 or later, run:

```bash
node --test tests/landing.test.mjs
```
