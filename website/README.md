# Automatron Website

The official landing page for **Automatron: The Secure Desktop Layer for AI Agents**.

## Design & Technology

- **Framework:** [Astro](https://astro.build/) v7 static generation
- **Visual system:** dark developer-tool interface with crimson/coral accents, subtle grids, atmospheric light effects, and glass panels
- **Interactive product demos:**
  - Agent execution console
  - Permission Gate Simulator: in-scope, general-consent, credential-gate, and absolute-floor scenarios
  - UI Spanning Tree visualizer
  - Always-visible Floating Orb HUD with an emergency kill-switch demo (`Ctrl+Shift+K`)
  - Capability bento grid and system architecture diagram

## Commands

| Command | Action |
| :--- | :--- |
| `npm run dev` | Start the local development server |
| `npm run build` | Generate the production site in `./dist/` |
| `npm run preview` | Preview the production build locally |

## Project Structure

```text
./
├── public/                   # Static files and favicons
├── src/
│   ├── components/
│   │   ├── Navigation.astro  # Site navigation and action controls
│   │   ├── Hero.astro        # Hero section and interactive console
│   │   ├── Features.astro    # Capability overview
│   │   ├── Security.astro    # Scoped-consent security model
│   │   ├── Architecture.astro# System data-flow diagram
│   │   ├── CodeExample.astro # API and configuration examples
│   │   ├── CTA.astro         # Call-to-action and footer
│   │   └── FloatingOrbHUD.astro # Runtime HUD demo
│   ├── layouts/
│   │   └── Layout.astro      # Global tokens, typography, and page shell
│   └── pages/
│       └── index.astro       # Homepage route
├── astro.config.mjs
└── package.json
```
