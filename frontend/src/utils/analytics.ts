declare global {
  interface Window {
    dataLayer?: unknown[];
    gtag?: (...args: unknown[]) => void;
    clarity?: ((...args: unknown[]) => void) & { q?: unknown[][] };
  }
}

let initializedGa4: string | null = null;
let initializedClarity: string | null = null;

/**
 * Dynamically initializes GA4 and Microsoft Clarity from server-validated IDs.
 * Uses external script loading only (no inline scripts) to keep CSP strict.
 * Never transmits PII (emails, nicknames, or personal ledger notes).
 */
export function initAnalytics(config: {
  ga4_measurement_id: string | null;
  clarity_project_id: string | null;
}): void {
  const ga4Id = config.ga4_measurement_id;
  if (ga4Id && initializedGa4 !== ga4Id && /^G-[A-Z0-9]+$/i.test(ga4Id)) {
    initializedGa4 = ga4Id;
    window.dataLayer = window.dataLayer || [];
    // gtag.js only processes `Arguments` objects from dataLayer (Google's snippet is
    // `function gtag(){dataLayer.push(arguments);}`); pushing a rest-args array is ignored.
    window.gtag = function gtag() {
      // eslint-disable-next-line prefer-rest-params
      window.dataLayer?.push(arguments);
    };
    window.gtag("js", new Date());
    // send_page_view counts the first page; SPA route changes (pushState/popstate) are
    // counted by GA4 enhanced measurement ("page changes based on browser history events"),
    // so no manual page_view events are sent to avoid double counting.
    window.gtag("config", ga4Id, {
      anonymize_ip: true,
      send_page_view: true,
    });

    const script = document.createElement("script");
    script.async = true;
    script.src = `https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(ga4Id)}`;
    document.head.appendChild(script);
  }

  const clarityId = config.clarity_project_id;
  if (clarityId && initializedClarity !== clarityId && /^[a-z0-9]+$/i.test(clarityId)) {
    initializedClarity = clarityId;
    if (!window.clarity) {
      const fn = function clarityQueue(...args: unknown[]) {
        (fn.q = fn.q || []).push(args);
      } as ((...args: unknown[]) => void) & { q?: unknown[][] };
      window.clarity = fn;
    }

    const script = document.createElement("script");
    script.async = true;
    script.src = `https://www.clarity.ms/tag/${encodeURIComponent(clarityId)}`;
    document.head.appendChild(script);
  }
}

export function trackEvent(
  eventName: string,
  params?: Record<string, string | number | boolean>,
): void {
  if (initializedGa4 && typeof window.gtag === "function") {
    window.gtag("event", eventName, params ?? {});
  }
  if (initializedClarity && typeof window.clarity === "function") {
    window.clarity("event", eventName);
    if (params) {
      for (const [key, val] of Object.entries(params)) {
        if (typeof val === "string" || typeof val === "number" || typeof val === "boolean") {
          window.clarity("set", `${eventName}_${key}`, String(val));
        }
      }
    }
  }
}
